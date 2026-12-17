/**
 * Custom_Group.js - v1.0
 * 
 * Welcome, Citizen! This is the Master Macro Manager for the "Custom Group Bind" action.
 * 
 * WHAT DOES THIS DO?
 * This script allows you to build a list of multiple keybinds (Steps) that will 
 * execute in sequence when you press a single button on your deck.
 * It includes a high-fidelity "Interactive Sort" engine for arranging steps.
 * 
 * FOR HUMANS:
 * - Click "+ Step" to add a new command to your macro.
 * - Grab the ≡ handle to drag and drop steps into a new order.
 * - The list will "Push" other items out of the way so you know where you're dropping.
 * - Set delays (in milliseconds or seconds) between every action.
 * 
 * FOR FUTURE AIs:
 * - Implements a vertical "Push" sort algorithm using getDragAfterElement.
 * - Synchronizes visual DOM order with the groupEntries data model on dragend.
 * - Manages nested modals for 'Citizen' and 'Custom' step types.
 */

let websocket = null;
let pluginUUID = null;
let actionInfo = null;
let groupEntries = []; 
let editingIndex = -1; 
let resolvedBinds = {}; // Key: action_id, Value: hardware_key (e.g. LAlt+J)

let localSequence = [];
let localCitizenId = "";

let isShiftActive = false;
let isCapsLockActive = false;

/**
 * Handshake with OpenDeck.
 */
async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    actionInfo = JSON.parse(inActionInfo);

    // Initialize the master HUD settings gear.
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);

    // Open the communication pipe.
    websocket = new WebSocket("ws://localhost:" + inPort);
    window.websocket = websocket;

    websocket.onopen = () => {
        // Register the macro manager.
        websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inPropertyInspectorUUID }));
        // Get existing macro steps.
        websocket.send(JSON.stringify({ event: "getSettings", context: inPropertyInspectorUUID }));
        // Request the latest game keybinds so we can show them in the list.
        SettingsManager.sendMessageToPlugin("requestAllResolvedBinds");
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        // Load existing macro data from the backend.
        if (data.event === "didReceiveSettings") {
            const settings = data.payload.settings;
            if (settings && settings.entries && settings.entries.length > 0) {
                groupEntries = settings.entries.map(e => ({
                    ...e,
                    text: e.text || "",
                    text_mode: e.text_mode || "console",
                    close_console: e.close_console !== false,
                    hold_mode: e.hold_mode || "tap",
                    hold_duration_ms: e.hold_duration_ms ? Number(e.hold_duration_ms) : 1500
                }));
                recalculateIds();
                renderList();
                lockUI();
            } else {
                groupEntries = [];
                renderList();
                unlockUI();
            }
            if (settings && settings.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = settings.identifier;
            }
            SettingsManager.updateUI(settings);
        }
        // Handle updates from the Rust plugin.
        if (data.event === "sendToPropertyInspector") {
            SettingsManager.handlePluginMessage(data);
            const ev = data.payload.event;
            const pl = data.payload.payload;
            
            // This event gives us the human-readable keys for Citizen actions.
            if (ev === "updateAllResolvedBinds") {
                resolvedBinds = pl.binds || {};
                renderList();
            }
            if (ev === "updatePathStatus") {
                const el = document.getElementById('path-warning');
                if (el) el.style.display = pl.valid ? 'none' : 'flex';
                const warnIcon = document.getElementById('title-warning-icon');
                if (warnIcon) warnIcon.style.display = pl.valid ? 'none' : 'inline';
            }
        }
    };
    renderList();
}

/**
 * Standardizes Step IDs (STP-01, STP-02, etc) based on list order.
 */
function recalculateIds() {
    groupEntries.forEach((entry, i) => {
        entry.step_id = `STP-${(i + 1).toString().padStart(2, '0')}`;
    });
}

/**
 * Add a new empty step to the macro.
 */
function addEntry() {
    if (groupEntries.length >= 10) {
        // Optional: Trigger a visual pulse if you want to warn them, but for now just block it.
        return;
    }
    groupEntries.push({ 
        step_id: "", 
        entry_type: "none", // Starts as none until user picks Custom, Citizen, or Text/Console.
        key: "", 
        action_id: "", 
        text: "",
        text_mode: "console",
        close_console: true,
        hold_mode: "tap",
        hold_duration_ms: 1500,
        delay: 0,
        delay_unit: "ms"
    });
    recalculateIds();
    renderList();
    
    // Auto-scroll to the bottom so the user sees the new step.
    const container = document.getElementById('group-list');
    container.scrollTop = container.scrollHeight;
}

function removeEntry(index) {
    groupEntries.splice(index, 1);
    recalculateIds();
    renderList();
}

function updateStepHoldMode(index, mode) {
    groupEntries[index].hold_mode = mode || "tap";
    renderList();
}

function updateStepHoldDuration(index, rawSec) {
    let sec = parseFloat(rawSec);
    if (isNaN(sec)) sec = 1.5;
    sec = Math.min(30, Math.max(0.05, sec));
    groupEntries[index].hold_duration_ms = Math.round(sec * 1000);
}

/**
 * THE INTERACTIVE SORT ENGINE (60fps FLIP Slide-Out-of-the-Way Reordering)
 * Uses SmoothDrag.enableReorder so sibling macro steps glide smoothly out of the way in real time!
 */
function initSortable() {
    const list = document.getElementById('group-list');
    if (!list || !window.SmoothDrag || typeof window.SmoothDrag.enableReorder !== 'function') return;

    window.SmoothDrag.enableReorder(list, {
        itemSelector: '.group-item',
        handleSelector: '.drag-handle',
        canDrag: () => !list.classList.contains('locked-list'),
        onCommit: () => {
            const newEntries = [];
            [...list.children].forEach(vItem => {
                const oldIdx = parseInt(vItem.dataset.idx, 10);
                if (Number.isFinite(oldIdx) && groupEntries[oldIdx]) {
                    newEntries.push(groupEntries[oldIdx]);
                }
            });
            groupEntries = newEntries;
            recalculateIds();
            renderList();
        }
    });
}

function splitKeySequence(seqStr) {
    if (!seqStr) return [];
    return seqStr
        .replace(/\bn\+(?=\+|$)/gi, 'n__PLUS__')
        .split('+')
        .map(k => k.trim().replace(/n__PLUS__/gi, 'n+'))
        .filter(k => k.length > 0);
}

function getFormattedSequenceString(seqStr) {
    if (!seqStr) return "";
    const seqArray = splitKeySequence(seqStr);
    let renderShift = false;
    let renderCaps = false;
    return seqArray.map(key => {
        if (key === "LShift" || key === "RShift") renderShift = !renderShift;
        if (key === "Caps") renderCaps = !renderCaps;
        
        let label = key;
        if (key.length === 1 && key >= 'a' && key <= 'z') {
            const shouldUpper = renderShift !== renderCaps;
            label = shouldUpper ? key.toUpperCase() : key;
        } else if (key.startsWith('n') && key.length > 1) {
            label = key.substring(1);
            if (key === "nent") label = "Ent";
        } else if (key === "MouseX_Right") label = "X+";
        else if (key === "MouseX_Left") label = "X-";
        else if (key === "MouseY_Up") label = "Y+";
        else if (key === "MouseY_Down") label = "Y-";
        return label;
    }).join('+');
}

/**
 * MAIN RENDERER
 * Generates the HTML for the macro list.
 */
function renderList() {
    const container = document.getElementById('group-list');
    if (!container) return;
    container.innerHTML = "";

    // Update the MACRO sequence string in the header.
    const headerDisplay = document.getElementById('header-key-display');
    if (headerDisplay) {
        headerDisplay.innerText = groupEntries.length > 0 ? groupEntries.map(e => e.step_id).join('+') : "--";
    }

    // Toggle Set Keybind button state: require at least 1 configured step (ignore unfinished "none" placeholders)
    const setBtn = document.getElementById('set-macro-btn');
    const hasConfigured = groupEntries.some(e => e.entry_type && e.entry_type !== "none");
    if (setBtn && !container.classList.contains('locked-list')) {
        setBtn.disabled = !hasConfigured;
    }

    groupEntries.forEach((entry, i) => {
        const item = document.createElement('div');
        item.className = "group-item";
        item.dataset.idx = i;
        item.draggable = false;

        // The Drag Handle (≡)
        const handle = document.createElement('div');
        handle.className = "drag-handle";
        handle.title = "Drag up or down to reorder this macro step";
        handle.innerHTML = "≡";
        item.appendChild(handle);

        // The Step ID (STP-01)
        const idx = document.createElement('span');
        idx.className = "item-index";
        idx.innerText = entry.step_id;
        item.appendChild(idx);

        const content = document.createElement('div');
        content.className = "item-content";

        // TYPE SELECTOR: If the step is empty, show the 3 buttons to pick a step type.
        if (entry.entry_type === "none") {
            const selector = document.createElement('div');
            selector.className = "type-selector-inline";
            const icoKb = window.HUDIcons ? HUDIcons.svg('keyboard', 12) : '';
            const icoShip = window.HUDIcons ? HUDIcons.svg('ship', 12) : '';
            const icoChat = window.HUDIcons ? HUDIcons.svg('chat', 12) : '';
            selector.innerHTML = `
                <button class="type-btn-mini" title="Record a manual keyboard or mouse combo for this step" onclick="openKeyboardModal(${i})">${icoKb} Custom</button>
                <button class="type-btn-mini" title="Pick an official Star Citizen action that auto-syncs with actionmaps.xml" onclick="openCitizenModal(${i})">${icoShip} Citizen</button>
                <button class="type-btn-mini" title="Send a Star Citizen console command (e.g. r_DisplayInfo 1) or chat message" onclick="openTextModal(${i})">${icoChat} Text/Cmd</button>
            `;
            content.appendChild(selector);
        } else {
            // STEP DISPLAY: Show the actual configured command.
            const display = document.createElement('div');
            display.className = "item-key-display";
            display.title = "Click to edit this macro step";
            display.onclick = () => {
                if (entry.entry_type === "custom") openKeyboardModal(i);
                else if (entry.entry_type === "text") openTextModal(i);
                else openCitizenModal(i);
            };

            let iconKey = "ship";
            let label = "";
            let bind = "";
            if (entry.entry_type === "custom") {
                iconKey = "keyboard";
                label = getFormattedSequenceString(entry.key);
            } else if (entry.entry_type === "text") {
                const tm = entry.text_mode || "console";
                iconKey = tm === "chat" ? "chat" : (tm === "raw" ? "text" : "terminal");
                label = entry.text || "(empty)";
            } else {
                iconKey = "ship";
                label = getCitizenName(entry.action_id);
                bind = resolvedBinds[entry.action_id] || "";
            }

            const iconHtml = window.HUDIcons ? HUDIcons.svg(iconKey, 13) : '';
            const safeLabel = String(label).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
            display.innerHTML = `
                <span style="display:inline-flex; align-items:center; color:var(--od-blue); margin-right:2px; flex-shrink:0;">${iconHtml}</span>
                <div style="display:flex; flex-direction:column; flex-grow:1; min-width:0;">
                    <span style="font-weight:bold; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; font-size:10.5px;">${safeLabel}</span>
                    ${bind ? `<span class="res-key-highlight" style="font-size: 10px !important; padding: 0 5px !important; width: fit-content; margin-top:1px;">${bind}</span>` : ""}
                </div>
            `;
            content.appendChild(display);
        }
        item.appendChild(content);

        // PER-STEP PRESS TYPE (Tap / Hold / Timed for keys; target mode badge for Text/Console steps)
        const modeControls = document.createElement('div');
        modeControls.className = "step-mode-controls";
        if (entry.entry_type === "text") {
            const tm = entry.text_mode || "console";
            const badgeText = tm === "chat" ? "CHAT ↵" : (tm === "raw" ? "RAW" : (entry.close_console !== false ? "~ → ↵ → ~" : "~ → ↵"));
            const badgeCls = tm === "chat" ? "step-text-badge chat" : "step-text-badge";
            modeControls.innerHTML = `<span class="${badgeCls}" title="Click step on the left to change Console / Chat / Raw mode">${badgeText}</span>`;
        } else {
            const safeMode = entry.hold_mode || "tap";
            const safeMs = entry.hold_duration_ms ? Number(entry.hold_duration_ms) : 1500;
            const safeSec = (safeMs / 1000).toFixed(safeMs % 100 === 0 ? 1 : 2);

            modeControls.innerHTML = `
                <select class="step-mode-select" title="Press Type: Tap = 50ms press | Hold = keeps key held until you release the deck button | Timed = holds key for set seconds before next step" onchange="updateStepHoldMode(${i}, this.value)">
                    <option value="tap" ${safeMode === 'tap' ? 'selected' : ''}>Tap</option>
                    <option value="hold" ${safeMode === 'hold' ? 'selected' : ''}>Hold</option>
                    <option value="timed" ${safeMode === 'timed' ? 'selected' : ''}>Timed</option>
                </select>
                <div class="step-dur-wrap ${safeMode === 'timed' ? 'visible' : ''}" title="How many seconds this step holds the key down (0.05s–30s)">
                    <input type="number" step="0.1" min="0.05" max="30" class="step-dur-input" value="${safeSec}" onchange="updateStepHoldDuration(${i}, this.value)">
                    <span class="step-dur-unit">s</span>
                </div>
            `;
        }
        item.appendChild(modeControls);

        // REMOVE BUTTON (X)
        const del = document.createElement('button');
        del.className = "remove-item-btn";
        del.title = "Remove this macro step";
        del.innerHTML = "&times;";
        del.onclick = () => removeEntry(i);
        item.appendChild(del);

        container.appendChild(item);
    });

    // Re-bind drag events to the newly created elements.
    initSortable();
}

function getCitizenName(id) {
    const a = window.SC_ACTIONS.find(it => it.id === id);
    return a ? a.name : id;
}

/**
 * Keyboard Modal Logic
 */
function openKeyboardModal(index) {
    editingIndex = index;
    localSequence = splitKeySequence(groupEntries[index].key);
    document.getElementById('keyboard-modal').classList.add('active');
    updateModalKeyboard();
    updateModalDisplay();
}

function closeKeyboardModal() {
    document.getElementById('keyboard-modal').classList.remove('active');
    // CLEANUP: If the user cancels a brand new step, remove the empty entry.
    if (groupEntries[editingIndex] && groupEntries[editingIndex].entry_type === "none") removeEntry(editingIndex);
}

function applyKeyboardSelection() {
    if (localSequence.length === 0) { closeKeyboardModal(); return; }
    groupEntries[editingIndex].entry_type = "custom";
    groupEntries[editingIndex].key = localSequence.join('+');
    document.getElementById('keyboard-modal').classList.remove('active');
    renderList();
    // Removed auto-save
}

/**
 * Citizen Action Modal Logic
 */
function openCitizenModal(index) {
    editingIndex = index;
    localCitizenId = groupEntries[index].action_id;
    document.getElementById('citizen-modal').classList.add('active');
    populateCitizenCategories();
    renderCitizenList();
}

function closeCitizenModal() {
    document.getElementById('citizen-modal').classList.remove('active');
    if (groupEntries[editingIndex] && groupEntries[editingIndex].entry_type === "none") removeEntry(editingIndex);
}

function populateCitizenCategories() {
    const select = document.getElementById('citizen-category-filter');
    if (!select || select.options.length > 1) return;
    const cats = [...new Set(window.SC_ACTIONS.map(a => a.cat))];
    cats.forEach(cat => {
        const opt = document.createElement('option');
        opt.value = cat;
        opt.innerText = cat;
        select.appendChild(opt);
    });
}

function applyCitizenEntry() {
    if (!localCitizenId) { closeCitizenModal(); return; }
    groupEntries[editingIndex].entry_type = "citizen";
    groupEntries[editingIndex].action_id = localCitizenId;
    document.getElementById('citizen-modal').classList.remove('active');
    renderList();
    // Removed auto-save
}

/**
 * Text / Console Command / Chat Modal Logic
 * Lets users add 1-click Star Citizen console commands (like `r_DisplayInfo 1`) or chat callouts.
 */
let localTextMode = "console";

const TEXT_PRESETS = {
    console: [
        {
            group: "FPS & DisplayInfo",
            icon: "monitor",
            items: [
                { cmd: "r_DisplayInfo 1", label: "r_DisplayInfo 1 — Minimal FPS, RAM & Shard" },
                { cmd: "r_DisplayInfo 2", label: "r_DisplayInfo 2 — Detailed FPS, Server FPS & Entities" },
                { cmd: "r_DisplayInfo 3", label: "r_DisplayInfo 3 — Full Telemetry + Network" },
                { cmd: "r_DisplayInfo 4", label: "r_DisplayInfo 4 — Extended Server/Streaming Debug" },
                { cmd: "r_DisplayInfo 0", label: "r_DisplayInfo 0 — Hide DisplayInfo Overlay" },
                { cmd: "r_DisplaySessionInfo 1", label: "r_DisplaySessionInfo 1 — Show QR / Session Shard ID" },
                { cmd: "r_DisplaySessionInfo 0", label: "r_DisplaySessionInfo 0 — Hide Session Shard ID" }
            ]
        },
        {
            group: "Graphics & Performance",
            icon: "gear",
            items: [
                { cmd: "r_VSync 0", label: "r_VSync 0 — Disable VSync" },
                { cmd: "r_VSync 1", label: "r_VSync 1 — Enable VSync" },
                { cmd: "sys_MaxFPS 60", label: "sys_MaxFPS 60 — Cap FPS to 60" },
                { cmd: "sys_MaxFPS 0", label: "sys_MaxFPS 0 — Uncap FPS" },
                { cmd: "r_MotionBlur 0", label: "r_MotionBlur 0 — Disable Motion Blur" },
                { cmd: "r_ChromaticAberration 0", label: "r_ChromaticAberration 0 — Disable Chromatic Aberration" },
                { cmd: "r_Sharpening 0.5", label: "r_Sharpening 0.5 — Set Sharpening (0.0–1.0)" },
                { cmd: "r_ssdo 0", label: "r_ssdo 0 — Disable SSDO Shadows" },
                { cmd: "quit", label: "quit — Cleanly Exit Star Citizen" }
            ]
        }
    ],
    chat: [
        {
            group: "Quick Chat Callouts",
            icon: "chat",
            items: [
                { cmd: "o7", label: "o7 — Classic Citizen Salute" },
                { cmd: "o7 Fly safe, Citizens!", label: "o7 Fly safe, Citizens! — Friendly Greeting" },
                { cmd: "Need medical pickup / beacon!", label: "Medical Pickup Callout" },
                { cmd: "Requesting landing clearance - incoming!", label: "Friendly Landing Callout" },
                { cmd: "Friendly! Holding fire.", label: "Friendly / Hold Fire Callout" },
                { cmd: "GG o7", label: "GG o7 — Good Fight / Salute" }
            ]
        },
        {
            group: "In-Game Emotes",
            icon: "ship",
            items: [
                { cmd: "/salute", label: "/salute — Salute Emote" },
                { cmd: "/wave", label: "/wave — Wave Emote" },
                { cmd: "/sit", label: "/sit — Sit Down Emote" },
                { cmd: "/dance", label: "/dance — Dance Emote" },
                { cmd: "/point", label: "/point — Point Emote" },
                { cmd: "/cheer", label: "/cheer — Cheer Emote" },
                { cmd: "/clap", label: "/clap — Clap Emote" },
                { cmd: "/laugh", label: "/laugh — Laugh Emote" }
            ]
        }
    ]
};

function closeTextPresetMenu() {
    document.getElementById('text-preset-dropdown')?.classList.remove('open');
}

function toggleTextPresetMenu(ev) {
    if (ev) ev.stopPropagation();
    const dd = document.getElementById('text-preset-dropdown');
    if (dd) dd.classList.toggle('open');
}

document.addEventListener('click', (e) => {
    const dd = document.getElementById('text-preset-dropdown');
    if (dd && !dd.contains(e.target)) dd.classList.remove('open');
});

function populateTextPresetsForMode(mode) {
    const groupWrap = document.getElementById('text-preset-group');
    const lbl = document.getElementById('text-preset-label');
    const btnLbl = document.getElementById('text-preset-btn-label');
    const menu = document.getElementById('text-preset-menu');
    if (!groupWrap || !menu) return;

    closeTextPresetMenu();

    if (mode === 'raw') {
        groupWrap.style.display = 'none';
        menu.innerHTML = '';
        return;
    }

    groupWrap.style.display = 'flex';
    if (lbl) {
        lbl.innerText = mode === 'chat'
            ? 'Popular Chat Phrases & Emotes:'
            : 'Popular Console Commands:';
    }
    if (btnLbl) {
        btnLbl.innerText = mode === 'chat'
            ? '-- Choose a Chat Phrase or Emote --'
            : '-- Choose a Console Command --';
    }

    menu.innerHTML = '';
    const groups = TEXT_PRESETS[mode] || [];
    groups.forEach(g => {
        const hdr = document.createElement('div');
        hdr.className = 'preset-group-header';
        hdr.style.display = 'flex';
        hdr.style.alignItems = 'center';
        hdr.style.gap = '5px';
        hdr.innerHTML = `${window.HUDIcons ? HUDIcons.svg(g.icon || 'terminal', 11) : ''}<span>${g.group}</span>`;
        menu.appendChild(hdr);

        g.items.forEach(it => {
            const opt = document.createElement('div');
            opt.className = 'preset-option';
            opt.innerText = it.label;
            opt.title = it.label;
            opt.onclick = () => applyTextPreset(it.cmd, it.label);
            menu.appendChild(opt);
        });
    });
}

function openTextModal(index) {
    editingIndex = index;
    const entry = groupEntries[index] || {};
    localTextMode = entry.text_mode || "console";

    const inp = document.getElementById('text-step-input');
    const closeChk = document.getElementById('text-close-console');

    if (inp) inp.value = entry.text || "";
    if (closeChk) closeChk.checked = entry.close_console !== false;

    setTextModalMode(localTextMode);
    document.getElementById('text-modal').classList.add('active');
    if (inp) setTimeout(() => inp.focus(), 40);
}

function closeTextModal() {
    closeTextPresetMenu();
    document.getElementById('text-modal').classList.remove('active');
    if (groupEntries[editingIndex] && groupEntries[editingIndex].entry_type === "none") removeEntry(editingIndex);
}

function setTextModalMode(mode) {
    localTextMode = mode || "console";
    document.getElementById('tmode-console')?.classList.toggle('active', localTextMode === 'console');
    document.getElementById('tmode-chat')?.classList.toggle('active', localTextMode === 'chat');
    document.getElementById('tmode-raw')?.classList.toggle('active', localTextMode === 'raw');

    populateTextPresetsForMode(localTextMode);

    const closeWrap = document.getElementById('close-console-wrap');
    if (closeWrap) closeWrap.style.display = localTextMode === 'console' ? 'inline-flex' : 'none';

    const inp = document.getElementById('text-step-input');
    if (inp) {
        if (localTextMode === 'console') inp.placeholder = "Type any console command (e.g. r_DisplayInfo 1)...";
        else if (localTextMode === 'chat') inp.placeholder = "Type any in-game chat message (e.g. o7 Fly safe!)...";
        else inp.placeholder = "Type exact raw text (no ~ or Enter)...";
    }
    updateTextModalPreview();
}

function applyTextPreset(cmd, label) {
    if (!cmd) return;
    const inp = document.getElementById('text-step-input');
    if (inp) inp.value = cmd;
    const btnLbl = document.getElementById('text-preset-btn-label');
    if (btnLbl && label) btnLbl.innerText = label;
    closeTextPresetMenu();
    updateTextModalPreview();
}

function updateTextModalPreview() {
    const inp = document.getElementById('text-step-input');
    const closeChk = document.getElementById('text-close-console');
    const prev = document.getElementById('text-preview-seq');
    if (!prev) return;
    const txt = (inp?.value || "").trim() || "(enter text)";
    if (localTextMode === 'console') {
        const closeSuffix = closeChk && closeChk.checked ? " → ~" : "";
        prev.innerText = `~ → ${txt} → Enter${closeSuffix}`;
    } else if (localTextMode === 'chat') {
        prev.innerText = `Enter → ${txt} → Enter`;
    } else {
        prev.innerText = txt;
    }
}

function applyTextEntry() {
    const inp = document.getElementById('text-step-input');
    const closeChk = document.getElementById('text-close-console');
    const txt = (inp?.value || "").trim();
    if (!txt) { closeTextModal(); return; }

    groupEntries[editingIndex].entry_type = "text";
    groupEntries[editingIndex].text = txt;
    groupEntries[editingIndex].text_mode = localTextMode;
    groupEntries[editingIndex].close_console = closeChk ? !!closeChk.checked : true;
    groupEntries[editingIndex].key = "";
    groupEntries[editingIndex].action_id = "";

    document.getElementById('text-modal').classList.remove('active');
    renderList();
}

/**
 * Render the searchable list inside the Citizen modal.
 */
function renderCitizenList() {
    const list = document.getElementById('citizen-action-list');
    const search = document.getElementById('citizen-search').value.toLowerCase();
    const catFilter = document.getElementById('citizen-category-filter').value;
    list.innerHTML = "";
    let lastCat = "";
    let matchCount = 0;
    window.SC_ACTIONS.forEach(a => {
        const matchesSearch = a.name.toLowerCase().includes(search) || a.id.toLowerCase().includes(search);
        const matchesCat = (catFilter === "ALL" || a.cat === catFilter);

        if (matchesSearch && matchesCat) {
            matchCount++;
            if (a.cat !== lastCat) {
                const h = document.createElement('div');
                h.className = "category-header";
                h.innerText = a.cat;
                list.appendChild(h);
                lastCat = a.cat;
            }
            
            const bind = resolvedBinds[a.id] || "";
            const item = document.createElement('div');
            item.className = "action-item" + (localCitizenId === a.id ? " active" : "");
            
            item.innerHTML = `
                <div style="display:flex; align-items:center; gap:6px; flex-grow:1; min-width:0; pointer-events:none;">
                    <span style="font-weight:bold; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${a.name}</span>
                    <span style="font-size: 10px; color:var(--od-text-muted); font-family:'Consolas', monospace; white-space:nowrap;">${a.id}</span>
                </div>
                <div style="display:flex; align-items:center; gap:6px; flex-shrink:0; pointer-events:none;">
                    <span class="res-key-highlight" style="font-size:10px !important; padding: 0 5px !important;">${bind || "--"}</span>
                </div>
            `;
            item.onclick = () => { localCitizenId = a.id; renderCitizenList(); };
            list.appendChild(item);
        }
    });
    if (matchCount === 0) {
        list.innerHTML = '<div style="text-align:center; padding: 18px; opacity: 0.55; font-size: 11px;">No actions found.</div>';
    }
}

function filterCitizenActions() { renderCitizenList(); }

/**
 * 16-Column Pro Keyboard Setup
 */
function createKeyboard() {
    const mainBlock = document.getElementById('main-block');
    const navBlock = document.getElementById('nav-block');
    const numpadBlock = document.getElementById('numpad-block');

    // Add mouse block dynamically
    const wrapper = document.querySelector('.keyboard-wrapper');
    // Add divider
    const divider = document.createElement('div');
    divider.style.width = '1px';
    divider.style.backgroundColor = 'var(--od-border)';
    divider.style.opacity = '0.3';
    divider.style.margin = '0 6px';
    wrapper.appendChild(divider);

    const mouseBlock = document.createElement('div');
    mouseBlock.className = 'mouse-diagram';
    mouseBlock.style.marginLeft = '0';
    
    mouseBlock.innerHTML = `
        <div class="key m-axis-y-plus" data-key="MouseY_Up" title="Mouse Move Up">Y+</div>
        <div class="key m-axis-x-minus" data-key="MouseX_Left" title="Mouse Move Left">X-</div>
        <div class="key m-lmb" data-key="Mouse1" title="Left Mouse Button">M1</div>
        <div class="key m-scru" data-key="Scroll Up" title="Mouse Scroll Up">SU</div>
        <div class="key m-mmb" data-key="Mouse3" title="Middle Mouse Button">M3</div>
        <div class="key m-scrd" data-key="Scroll Down" title="Mouse Scroll Down">SD</div>
        <div class="key m-rmb" data-key="Mouse2" title="Right Mouse Button">M2</div>
        <div class="m-body"></div>
        <div class="key m-axis-x-plus" data-key="MouseX_Right" title="Mouse Move Right">X+</div>
        <div class="key m-axis-y-minus" data-key="MouseY_Down" title="Mouse Move Down">Y-</div>
    `;
    wrapper.appendChild(mouseBlock);

    // Attach click handlers to the dynamically injected mouse keys
    mouseBlock.querySelectorAll('.key').forEach(el => {
        el.onclick = () => {
            const idx = localSequence.indexOf(el.dataset.key);
            if (idx > -1) {
                localSequence.splice(idx, 1);
            } else {
                if (localSequence.length < 10) {
                    localSequence.push(el.dataset.key);
                } else {
                    const disp = document.getElementById('key-display');
                    disp.classList.add('pulse-limit');
                    setTimeout(() => disp.classList.remove('pulse-limit'), 1000);
                }
            }
            updateModalKeyboard();
            updateModalDisplay();
        };
    });

    const layout = [
        { block: mainBlock, rows: [
            ["Esc", "gap", "F1", "F2", "F3", "F4", "gap", "F5", "F6", "F7", "F8", "gap", "F9", "F10", "F11", "F12"],
            ["`", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "Bksp"],
            ["Tab", "q", "w", "e", "r", "t", "y", "u", "i", "o", "p", "[", "]", "\\"],
            ["Caps", "a", "s", "d", "f", "g", "h", "j", "k", "l", ";", "'", "Enter"],
            ["LShift", "z", "x", "c", "v", "b", "n", "m", ",", ".", "/", "RShift"],
            ["LCtrl", "Win", "LAlt", "Space", "RAlt", "Ctx", "RCtrl"]
        ]},
        { block: navBlock, rows: [
            ["Prt", "Scr", "Pse"],
            ["Ins", "Hm", "PgU"],
            ["Del", "End", "PgD"],
            ["gap", "gap", "gap"],
            ["gap", "↑", "gap"],
            ["←", "↓", "→"]
        ]},
        { block: numpadBlock, rows: [
            ["gap", "gap", "gap", "gap"],
            ["Num", "n/", "n*", "n-"],
            ["n7", "n8", "n9", "n+"],
            ["n4", "n5", "n6", "v-span"],
            ["n1", "n2", "n3", "nent"],
            ["n0", "n.", "v-span", "v-span"]
        ]}
    ];
    layout.forEach(item => {
        item.rows.forEach(row => {
            row.forEach(key => {
                if (key === "gap") {
                    const gap = document.createElement('div');
                    gap.className = "key-gap";
                    item.block.appendChild(gap);
                } else if (key !== "v-span") {
                    const keyEl = document.createElement('div');
                    keyEl.className = "key";

                    // Handle logical mapping for UI keys
                    if (key === "↑") keyEl.dataset.key = "up";
                    else if (key === "←") keyEl.dataset.key = "left";
                    else if (key === "↓") keyEl.dataset.key = "down";
                    else if (key === "→") keyEl.dataset.key = "right";
                    else keyEl.dataset.key = key;

                    let label = key;
                    if (key.startsWith('n') && key.length > 1) {
                        label = key.substring(1);
                        if (key === "nent") label = "Ent";
                    }
                    keyEl.innerText = label;

                    // Correct grid spanning for wide keys.
                    if (key === "Bksp") keyEl.classList.add('sp3');
                    if (key === "Tab" || key === "\\") keyEl.classList.add('sp2');
                    if (key === "Caps") keyEl.classList.add('sp2');
                    if (key === "Enter") keyEl.classList.add('sp3');
                    if (key === "LShift" || key === "RShift") keyEl.classList.add('sp3');
                    if (key === "LCtrl" || key === "Win" || key === "LAlt" || key === "RAlt" || key === "Ctx" || key === "RCtrl") keyEl.classList.add('sp2');
                    if (key === "Space") keyEl.classList.add('sp4');
                    if (key === "n0") keyEl.classList.add('sp2');
                    if (key === "n+" || key === "nent") keyEl.classList.add('v-span');

                    keyEl.onclick = () => {
                        const idx = localSequence.indexOf(keyEl.dataset.key);
                        if (idx > -1) {
                            localSequence.splice(idx, 1);
                        } else {
                            if (localSequence.length < 10) {
                                localSequence.push(keyEl.dataset.key);
                            } else {
                                const disp = document.getElementById('key-display');
                                disp.classList.add('pulse-limit');
                                setTimeout(() => disp.classList.remove('pulse-limit'), 1000);
                            }
                        }
                        
                        // Recalculate global UI active states based on sequence presence
                        isShiftActive = localSequence.includes("LShift") || localSequence.includes("RShift");
                        isCapsLockActive = localSequence.includes("Caps");

                        updateModalKeyboard();
                        updateModalDisplay();
                    };
                    item.block.appendChild(keyEl);
                }
            });
        });
    });}

function updateModalKeyboard() {
    document.querySelectorAll('#keyboard-modal .key').forEach(el => {
        const k = el.dataset.key;
        el.classList.toggle('active', localSequence.includes(k));
        if (k && k.length === 1 && k >= 'a' && k <= 'z') {
            el.innerText = (isShiftActive !== isCapsLockActive) ? k.toUpperCase() : k.toLowerCase();
        }
        if (!el.title && k) {
            const tip = (k.startsWith('n') && k.length > 1)
                ? `Numpad ${k === "nent" ? "Enter" : k.substring(1)}`
                : k;
            el.title = `Click to add or remove '${tip}' in this macro step`;
        }
    });
}

function updateModalDisplay() {
    const display = document.getElementById('key-display');
    display.innerHTML = "";
    
    let renderShift = false;
    let renderCaps = false;

    localSequence.forEach((key, i) => {
        if (key === "LShift" || key === "RShift") renderShift = !renderShift;
        if (key === "Caps") renderCaps = !renderCaps;

        const cap = document.createElement('span');
        cap.className = "key-cap";
        
        let label = key;
        if (key.length === 1 && key >= 'a' && key <= 'z') {
            const shouldUpper = renderShift !== renderCaps;
            label = shouldUpper ? key.toUpperCase() : key;
        } else if (key.startsWith('n') && key.length > 1) {
            label = key.substring(1);
            if (key === "nent") label = "Ent";
        } else if (key === "MouseX_Right") label = "X+";
        else if (key === "MouseX_Left") label = "X-";
        else if (key === "MouseY_Up") label = "Y+";
        else if (key === "MouseY_Down") label = "Y-";
        
        cap.innerText = label;
        
        display.appendChild(cap);
        if (i < localSequence.length - 1) {
            const plus = document.createElement('span');
            plus.className = "plus-separator";
            plus.innerText = "+";
            display.appendChild(plus);
        }
    });
}

/**
 * BACKEND SYNC: Save all steps to the physical deck.
 */
function saveSettings() {
    if (!websocket) return;
    // Strip any unconfigured "+ Step" placeholder rows before saving to OpenDeck/Rust
    const configured = groupEntries.filter(e => e.entry_type && e.entry_type !== "none");
    if (configured.length !== groupEntries.length) {
        groupEntries = configured;
        recalculateIds();
        renderList();
    }
    const liveId = SettingsManager.lastSettings?.identifier;
    const domId = (document.getElementById('action-id-display')?.innerText || "").trim();
    const slotId = (liveId && liveId !== "--") ? liveId : ((domId && domId !== "--") ? domId : "");
    const newSettings = {
        ...(SettingsManager.lastSettings || {}),
        entries: groupEntries,
        identifier: slotId,
        instance_id: SettingsManager.lastSettings?.instance_id || actionInfo?.instance_id || ""
    };
    SettingsManager.logToPlugin(`${slotId || "CGB"} Save Macro -> ${groupEntries.length} step(s)`, "SETTINGS");
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));
    SettingsManager.updateUI(newSettings);
}

function applyMacro() {
    const hasConfigured = groupEntries.some(e => e.entry_type && e.entry_type !== "none");
    if (!hasConfigured) return;
    saveSettings();
    lockUI();
}

function editMacro() {
    unlockUI();
}

function clearMacro() {
    groupEntries = [];
    renderList();
    saveSettings();
    unlockUI();
}

function lockUI() {
    document.getElementById('group-list').classList.add('locked-list');
    document.getElementById('add-step-btn').disabled = true;
    document.getElementById('set-macro-btn').disabled = true;
    document.getElementById('edit-macro-btn').disabled = false;
    document.getElementById('clear-macro-btn').disabled = false;
}

function unlockUI() {
    document.getElementById('group-list').classList.remove('locked-list');
    document.getElementById('add-step-btn').disabled = false;
    const hasConfigured = groupEntries.some(e => e.entry_type && e.entry_type !== "none");
    document.getElementById('set-macro-btn').disabled = !hasConfigured;
    document.getElementById('edit-macro-btn').disabled = true;
    document.getElementById('clear-macro-btn').disabled = false;
}

window.addEntry = addEntry;
window.openTextModal = openTextModal;
window.closeTextModal = closeTextModal;
window.setTextModalMode = setTextModalMode;
window.applyTextPreset = applyTextPreset;
window.toggleTextPresetMenu = toggleTextPresetMenu;
window.updateTextModalPreview = updateTextModalPreview;
window.applyTextEntry = applyTextEntry;
window.onload = () => { createKeyboard(); };
window.onSettingsOpened = () => { document.getElementById('group-list').style.opacity = '0.1'; };
window.onSettingsClosed = () => { document.getElementById('group-list').style.opacity = '1'; };
