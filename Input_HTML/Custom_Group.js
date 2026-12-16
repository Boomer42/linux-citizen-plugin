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
 * FOR NON-CODERS:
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
                groupEntries = settings.entries;
                recalculateIds();
                renderList();
                lockUI();
            } else {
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
        entry_type: "none", // Starts as none until user picks Custom or Citizen.
        key: "", 
        action_id: "", 
        delay: 50,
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
    // Removed auto-save
}

function updateDelay(index, value) {
    groupEntries[index].delay = parseFloat(value) || 0;
    // Removed auto-save
}

function updateDelayUnit(index, unit) {
    groupEntries[index].delay_unit = unit;
    // Removed auto-save
}

/**
 * THE INTERACTIVE SORT ENGINE
 * This calculates where your dragged step should land.
 */
function initSortable() {
    const list = document.getElementById('group-list');
    let draggingItem = null;

    [...list.children].forEach(item => {
        item.addEventListener('dragstart', (e) => {
            draggingItem = item;
            e.dataTransfer.effectAllowed = 'move';
            e.dataTransfer.setData('text/plain', item.dataset.idx);
            // Hide the original item slightly while dragging.
            setTimeout(() => item.classList.add('dragging'), 0);
        });

        item.addEventListener('dragend', () => {
            if (!draggingItem) return;
            draggingItem.classList.remove('dragging');
            
            // SYNC DATA MODEL: After the user drops, we see which DOM elements are where.
            const newEntries = [];
            [...list.children].forEach(vItem => {
                const oldIdx = parseInt(vItem.dataset.idx);
                newEntries.push(groupEntries[oldIdx]);
            });
            
            // Update our internal data to match the new visual order.
            groupEntries = newEntries;
            recalculateIds();
            renderList();
            // Removed auto-save // Save the new sequence to the hardware.
            draggingItem = null;
        });

        item.addEventListener('dragover', (e) => {
            e.preventDefault(); // Required to allow a drop.
            if (!draggingItem) return;
            
            // Find the element currently under the mouse.
            const afterElement = getDragAfterElement(list, e.clientY);
            if (afterElement == null) {
                list.appendChild(draggingItem); // Drop at the very end.
            } else {
                list.insertBefore(draggingItem, afterElement); // Drop before this element.
            }
        });
    });
}

/**
 * Vertical Position Helper: Determines which element the mouse is hovering over during a drag.
 */
function getDragAfterElement(container, y) {
    const draggableElements = [...container.querySelectorAll('.group-item:not(.dragging)')];
    return draggableElements.reduce((closest, child) => {
        const box = child.getBoundingClientRect();
        const offset = y - box.top - box.height / 2;
        if (offset < 0 && offset > closest.offset) {
            return { offset: offset, element: child };
        } else {
            return closest;
        }
    }, { offset: Number.NEGATIVE_INFINITY }).element;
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
        else if (key === "MouseY_Up") label = "Y-";
        else if (key === "MouseY_Down") label = "Y+";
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

    // Toggle Set Keybind button state based on entries
    const setBtn = document.getElementById('set-macro-btn');
    if (setBtn && !container.classList.contains('locked-list')) {
        setBtn.disabled = groupEntries.length === 0;
    }

    groupEntries.forEach((entry, i) => {
        const item = document.createElement('div');
        item.className = "group-item";
        item.dataset.idx = i;
        item.draggable = true;

        // The Drag Handle (≡)
        const handle = document.createElement('div');
        handle.className = "drag-handle";
        handle.innerHTML = "≡";
        item.appendChild(handle);

        // The Step ID (STP-01)
        const idx = document.createElement('span');
        idx.className = "item-index";
        idx.innerText = entry.step_id;
        item.appendChild(idx);

        const content = document.createElement('div');
        content.className = "item-content";

        // TYPE SELECTOR: If the step is empty, show the buttons to pick a type.
        if (entry.entry_type === "none") {
            const selector = document.createElement('div');
            selector.className = "type-selector-inline";
            selector.innerHTML = `
                <button class="type-btn-mini" onclick="openKeyboardModal(${i})">⌨️ Custom</button>
                <button class="type-btn-mini" onclick="openCitizenModal(${i})">🚀 Citizen</button>
            `;
            content.appendChild(selector);
        } else {
            // STEP DISPLAY: Show the actual configured command.
            const display = document.createElement('div');
            display.className = "item-key-display";
            display.onclick = () => {
                if (entry.entry_type === "custom") openKeyboardModal(i);
                else openCitizenModal(i);
            };

            const icon = entry.entry_type === "custom" ? "⌨️" : "🚀";
            const label = entry.entry_type === "custom" ? getFormattedSequenceString(entry.key) : getCitizenName(entry.action_id);
            const bind = entry.entry_type === "citizen" ? (resolvedBinds[entry.action_id] || "") : "";

            display.innerHTML = `
                <span style="font-size:14px; margin-right:4px; opacity:0.8;">${icon}</span>
                <div style="display:flex; flex-direction:column; flex-grow:1; min-width:0;">
                    <span style="font-weight:bold; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; font-size:10px;">${label}</span>
                    ${bind ? `<span class="res-key-highlight" style="font-size:8px !important; padding: 0 4px !important; width: fit-content; margin-top:1px;">${bind}</span>` : ""}
                </div>
            `;
            content.appendChild(display);
        }
        item.appendChild(content);

        // DELAY BOX: Standardized ms/s selection.
        const dBox = document.createElement('div');
        dBox.className = "item-delay-box-pro";
        
        // Fallback for legacy saved steps
        const safeDelay = entry.delay !== undefined ? entry.delay : 50;
        const safeUnit = entry.delay_unit || "ms";
        
        dBox.innerHTML = `
            <input type="number" step="any" class="delay-input-pro" value="${safeDelay}" oninput="updateDelay(${i}, this.value)">
            <select class="unit-select-pro" oninput="updateDelayUnit(${i}, this.value)">
                <option value="ms" ${safeUnit === 'ms' ? 'selected' : ''}>ms</option>
                <option value="s" ${safeUnit === 's' ? 'selected' : ''}>s</option>
            </select>
        `;
        item.appendChild(dBox);

        // REMOVE BUTTON (X)
        const del = document.createElement('button');
        del.className = "remove-item-btn";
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
 * Render the searchable list inside the Citizen modal.
 */
function renderCitizenList() {
    const list = document.getElementById('citizen-action-list');
    const search = document.getElementById('citizen-search').value.toLowerCase();
    const catFilter = document.getElementById('citizen-category-filter').value;
    list.innerHTML = "";
    let lastCat = "";
    window.SC_ACTIONS.forEach(a => {
        const matchesSearch = a.name.toLowerCase().includes(search) || a.id.toLowerCase().includes(search);
        const matchesCat = (catFilter === "ALL" || a.cat === catFilter);

        if (matchesSearch && matchesCat) {
            if (a.cat !== lastCat) {
                const h = document.createElement('div');
                h.className = "action-category";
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
                    <span style="font-size:7px; color:var(--od-text-muted); white-space:nowrap;">[ACT: ${a.id}]</span>
                </div>
                <div style="display:flex; align-items:center; gap:6px; flex-shrink:0; pointer-events:none;">
                    <span class="res-key-highlight" style="font-size:9px !important; padding: 0 4px !important;">${bind || "--"}</span>
                </div>
            `;
            item.onclick = () => { localCitizenId = a.id; renderCitizenList(); };
            list.appendChild(item);
        }
    });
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
        <div class="key m-axis-y-minus" data-key="MouseY_Up">Y-</div>
        <div class="key m-axis-x-minus" data-key="MouseX_Left">X-</div>
        <div class="key m-lmb" data-key="Mouse1">M1</div>
        <div class="key m-scru" data-key="Scroll Up">SU</div>
        <div class="key m-mmb" data-key="Mouse3">M3</div>
        <div class="key m-scrd" data-key="Scroll Down">SD</div>
        <div class="key m-rmb" data-key="Mouse2">M2</div>
        <div class="m-body"></div>
        <div class="key m-axis-x-plus" data-key="MouseX_Right">X+</div>
        <div class="key m-axis-y-plus" data-key="MouseY_Down">Y+</div>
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
        el.classList.toggle('active', localSequence.includes(el.dataset.key));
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
        else if (key === "MouseY_Up") label = "Y-";
        else if (key === "MouseY_Down") label = "Y+";
        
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
    const newSettings = {
        ...(SettingsManager.lastSettings || {}),
        entries: groupEntries,
        identifier: document.getElementById('action-id-display').innerText,
        instance_id: SettingsManager.lastSettings?.instance_id || actionInfo?.instance_id || ""
    };
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));
    SettingsManager.updateUI(newSettings);
}

function applyMacro() {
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
    document.getElementById('set-macro-btn').disabled = groupEntries.length === 0;
    document.getElementById('edit-macro-btn').disabled = true;
    document.getElementById('clear-macro-btn').disabled = false;
}

window.addEntry = addEntry;
window.onload = () => { createKeyboard(); };
window.onSettingsOpened = () => { document.getElementById('group-list').style.opacity = '0.1'; };
window.onSettingsClosed = () => { document.getElementById('group-list').style.opacity = '1'; };
