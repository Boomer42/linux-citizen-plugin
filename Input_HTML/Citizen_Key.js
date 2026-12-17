/**
 * Citizen_Key.js - v1.0
 * 
 * This is the Logic Engine for the "Standard Star Citizen Keybind" action.
 * 
 * WHAT DOES THIS DO?
 * It lets you search and select from a list of standard Star Citizen actions 
 * (like "Flight Ready" or "Eject") and automatically triggers the correct key.
 * 
 * FOR HUMANS:
 * - Use the search bar to find an action.
 * - Click an action to select it.
 * - Click "Set Keybind" to save it to your deck.
 * - The plugin automatically knows the key because it reads your game files!
 * 
 * FOR FUTURE AIs:
 * - Synchronizes with the backend's "Resolved Binds" map.
 * - Manages selection state and UI locking for reliability.
 * - Forwards global settings and activity logs via the SettingsManager.
 */

let websocket = null;
let pluginUUID = null;
let actionInfo = null;
let selectedAction = ""; // The currently clicked ID.
let savedAction = "";    // The ID currently saved in the deck.
let resolvedBinds = {};
let holdMode = "tap";       // "tap" | "hold" | "timed"
let holdDurationMs = 1500;  // Used when holdMode === "timed"

function populateCategories() {
    const dropdown = document.getElementById('category-filter');
    if (!dropdown || !window.SC_ACTIONS) return;
    // Don't duplicate options if already populated
    if (dropdown.options.length > 1) return;
    
    const cats = [...new Set(window.SC_ACTIONS.map(a => a.cat))];
    cats.forEach(cat => {
        const opt = document.createElement('option');
        opt.value = cat;
        opt.innerText = cat;
        dropdown.appendChild(opt);
    });
}

/**
 * Handshake with OpenDeck.
 */
async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    actionInfo = JSON.parse(inActionInfo);

    populateCategories();

    // Initialize the master HUD settings gear.
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);

    // Open the communication pipe.
    websocket = new WebSocket("ws://localhost:" + inPort);
    window.websocket = websocket;

    websocket.onopen = () => {
        // Register this button instance.
        websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inPropertyInspectorUUID }));
        // Request existing saved sequence.
        websocket.send(JSON.stringify({ event: "getSettings", context: inPropertyInspectorUUID }));
        // Request global settings.
        websocket.send(JSON.stringify({ event: "getGlobalSettings", context: inPropertyInspectorUUID }));
        // Request the current keybind resolution map.
        SettingsManager.sendMessageToPlugin("requestAllResolvedBinds");
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        // Handle settings received from the hardware.
        if (data.event === "didReceiveSettings") {
            const settings = data.payload.settings || data.payload;
            holdMode = (settings && settings.hold_mode) ? settings.hold_mode : "tap";
            holdDurationMs = (settings && settings.hold_duration_ms) ? Number(settings.hold_duration_ms) : 1500;
            syncHoldModeUI();

            if (settings && settings.action_id) {
                savedAction = settings.action_id;
                selectedAction = settings.action_id;
                lockUI();
            } else {
                savedAction = "";
                selectedAction = "";
                unlockUI(); // Ensure search, category, and list are interactive
            }
            // Update SettingsManager first so `lastSettings.identifier` is current before header labels render
            SettingsManager.updateUI(settings);
            updateUIHeaders();
            renderList();
        }

        // Handle events coming from the Rust backend.
        if (data.event === "sendToPropertyInspector") {
            const ev = data.payload.event;
            const pl = data.payload.payload;

            if (ev === "updateAllResolvedBinds") {
                resolvedBinds = pl.binds || {};
                updateUIHeaders();
                renderList();
            } else if (ev === "updatePathStatus") {
                const valid = !!(pl && pl.valid);
                const warnEl = document.getElementById('path-warning');
                const warnIco = document.getElementById('title-warning-icon');
                if (warnEl) warnEl.style.display = valid ? 'none' : 'flex';
                if (warnIco) warnIco.style.display = valid ? 'none' : 'inline-flex';
            }
            
            // Forward everything else to the master SettingsManager.
            SettingsManager.handlePluginMessage(data);
        }
    };
}

/**
 * Render the searchable list of Star Citizen actions.
 */
function renderList() {
    const list = document.getElementById('action-list');
    const searchInput = document.getElementById('action-search');
    const search = searchInput ? searchInput.value.toLowerCase() : "";
    const catFilter = document.getElementById('category-filter');
    const category = catFilter ? catFilter.value : "ALL";
    
    list.innerHTML = "";

    // Filter and sort the actions from our shared data file.
    const filtered = window.SC_ACTIONS.filter(a => {
        const matchesSearch = a.name.toLowerCase().includes(search) || a.id.toLowerCase().includes(search);
        const matchesCat = category === "ALL" || a.cat === category;
        return matchesSearch && matchesCat;
    });

    if (filtered.length === 0) {
        list.innerHTML = '<div style="text-align:center; padding: 20px; opacity:0.5;">No actions found.</div>';
        return;
    }

    let lastCat = "";

    filtered.forEach(action => {
        if (action.cat !== lastCat && category === "ALL") {
            const header = document.createElement('div');
            header.className = 'category-header';
            header.innerText = action.cat;
            list.appendChild(header);
            lastCat = action.cat;
        }

        const div = document.createElement('div');
        div.className = `action-item ${selectedAction === action.id ? 'active' : ''}`;
        
        const key = resolvedBinds[action.id] || "NONE";
        const displayKey = key === "NONE" ? "NONE" : formatCitizenKeyLabel(key);
        div.title = `${action.name} (${action.id}) — Keybind: ${displayKey}`;
        
        div.innerHTML = `
            <div style="display:flex; flex-direction:column; gap:2px; min-width:0; overflow:hidden;">
                <span style="font-weight:bold; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${escapeCitizenHtml(action.name)}</span>
                <span style="font-size:10px; color:var(--od-text-muted); font-family:'Consolas', monospace; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${escapeCitizenHtml(action.id)}</span>
            </div>
            <div class="res-key-display ${key !== "NONE" ? 'res-key-highlight' : 'res-key-none'}">${escapeCitizenHtml(displayKey)}</div>
        `;
        
        div.onclick = () => selectAction(action.id);
        list.appendChild(div);
    });
}

function escapeCitizenHtml(str) {
    return String(str || "")
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;");
}

function formatCitizenKeyLabel(seq) {
    return String(seq || "")
        .replace(/\bn\+(?=\+|$)/gi, 'n__PLUS__')
        .split('+')
        .map(t => t.trim().replace(/n__PLUS__/gi, 'n+'))
        .filter(Boolean)
        .map(tok => {
            if (tok === 'nent') return 'NumEnt';
            if (tok.startsWith('n') && tok.length > 1) return 'Num' + tok.slice(1);
            return tok;
        })
        .join('+');
}

function updateUIHeaders() {
    document.getElementById('action-id-display').innerText = SettingsManager.lastSettings?.identifier || "--";
    document.getElementById('selected-action-label').innerText = savedAction || "None";
    const resolved = resolvedBinds[savedAction];
    document.getElementById('resolved-key-label').innerText = resolved ? formatCitizenKeyLabel(resolved) : "--";
}

function selectAction(id) {
    if (savedAction) return; // Locked until user clicks Clear
    selectedAction = id;
    renderList();
    updateUIHeaders();
    const btn = document.getElementById('set-action-btn');
    if (btn) btn.disabled = false;
}

function selectHoldModePill(mode) {
    const sel = document.getElementById('hold-mode');
    if (sel) sel.value = mode;
    onHoldModeChanged();
}

function syncHoldModeUI() {
    const sel = document.getElementById('hold-mode');
    const durGroup = document.getElementById('hold-dur-group');
    const durInput = document.getElementById('hold-dur-sec');

    if (sel) sel.value = holdMode;
    document.querySelectorAll('#hold-mode-seg .studio-seg-btn').forEach(btn => {
        btn.classList.toggle('active', btn.dataset.mode === holdMode);
    });
    if (durInput) durInput.value = (holdDurationMs / 1000).toFixed(holdDurationMs % 100 === 0 ? 1 : 2);
    if (durGroup) durGroup.classList.toggle('visible', holdMode === 'timed');
}

function onHoldModeChanged() {
    const sel = document.getElementById('hold-mode');
    holdMode = sel ? sel.value : "tap";
    syncHoldModeUI();
    persistHoldModeIfSaved();
}

function onHoldDurationChanged() {
    const durInput = document.getElementById('hold-dur-sec');
    let sec = parseFloat(durInput ? durInput.value : "1.5");
    if (isNaN(sec)) sec = 1.5;
    sec = Math.min(30, Math.max(0.05, sec));
    holdDurationMs = Math.round(sec * 1000);
    syncHoldModeUI();
    persistHoldModeIfSaved();
}

/**
 * If a Citizen Keybind is already saved on this button, persist mode/duration tweaks immediately
 * (always merging SettingsManager.lastSettings so custom icons & instance_id stay intact).
 */
function persistHoldModeIfSaved() {
    if (!savedAction || !websocket) return;
    const slotId = SettingsManager.lastSettings?.identifier || "CZB";
    const newSettings = {
        ...(SettingsManager.lastSettings || {}),
        action_id: savedAction,
        hold_mode: holdMode,
        hold_duration_ms: holdDurationMs,
        instance_id: SettingsManager.lastSettings?.instance_id || "",
        identifier: SettingsManager.lastSettings?.identifier || ""
    };
    SettingsManager.logToPlugin(`${slotId} Press Mode -> mode='${holdMode}' (${holdDurationMs}ms)`, "SETTINGS");
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));
    SettingsManager.updateUI(newSettings);
}

/**
 * Save the selected action to the physical Stream Deck.
 */
function applySelection() {
    if (!selectedAction || !websocket) {
        SettingsManager.logToPlugin("Apply Citizen Keybind skipped: no action selected.", "SETTINGS", "WARN");
        return;
    }

    const cur = SettingsManager.lastSettings || {};
    const slotId = cur.identifier || "CZB";
    const resolved = resolvedBinds[selectedAction] || "NONE";
    const newSettings = {
        ...cur,
        action_id: selectedAction,
        hold_mode: holdMode,
        hold_duration_ms: holdDurationMs,
        instance_id: cur.instance_id || "",
        identifier: cur.identifier || ""
    };

    // Auto-populate Style 5 OLED Minimal Default & Pressed icons for this Citizen action
    // whenever the slot doesn't already hold a user-uploaded custom image. Both are stored
    // directly in img_default / img_pressed so the Default and Pressed icon buttons light up as "Set"
    // and can be cleared via right-click -> Clear Image or replaced with custom uploads anytime!
    let autoGeneratedNote = "";
    if (window.SCIconGenerator && typeof window.SCIconGenerator.generateCitizenKeyIcons === "function") {
        const actionObj = (window.SC_ACTIONS || []).find(a => a.id === selectedAction) || {
            id: selectedAction,
            name: selectedAction,
            cat: ""
        };
        const icons = window.SCIconGenerator.generateCitizenKeyIcons(actionObj);
        const applied = [];

        if (!cur.img_default || cur.auto_default_icon === true) {
            newSettings.img_default = icons.defaultUri;
            newSettings.auto_default_icon = true;
            applied.push("default");
        }
        if (!cur.img_pressed || cur.auto_pressed_icon === true) {
            newSettings.img_pressed = icons.pressedUri;
            newSettings.auto_pressed_icon = true;
            applied.push("pressed");
        }
        if (applied.length > 0) {
            autoGeneratedNote = `, oled_icons=[${applied.join('+')}]`;
        }
    }

    SettingsManager.logToPlugin(
        `${slotId} Apply Citizen Keybind -> action_id='${selectedAction}' (resolved='${resolved}', mode='${holdMode}', ${holdDurationMs}ms${autoGeneratedNote})`,
        "SETTINGS"
    );
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));

    savedAction = selectedAction;
    updateUIHeaders();
    lockUI();
    SettingsManager.updateUI(newSettings);
}

/**
 * Reset the button and unlock Search, Category, and Action List.
 * Clears auto-generated OLED icons back to idle default while preserving any user-uploaded custom images.
 */
function clearSelection() {
    const cur = SettingsManager.lastSettings || {};
    const slotId = cur.identifier || "CZB";
    SettingsManager.logToPlugin(`${slotId} Clear Citizen Keybind (was '${savedAction || "none"}')`, "SETTINGS");
    selectedAction = "";
    savedAction = "";
    unlockUI();

    const newSettings = {
        ...cur,
        action_id: "",
        hold_mode: holdMode,
        hold_duration_ms: holdDurationMs,
        instance_id: cur.instance_id || "",
        identifier: cur.identifier || ""
    };

    const restoreAutoDef = cur.auto_default_icon === true;
    const restoreAutoPrs = cur.auto_pressed_icon === true;

    if (restoreAutoDef) {
        newSettings.img_default = "";
        newSettings.auto_default_icon = false;
    }
    if (restoreAutoPrs) {
        newSettings.img_pressed = "";
        newSettings.auto_pressed_icon = false;
    }

    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));
    updateUIHeaders();
    renderList();
    SettingsManager.updateUI(newSettings);

    // Restore the space-helmeted OLED Penguin idle & pressed icons for unassigned Citizen Key Bind
    // (SettingsManager.restoreDefaultIcon attaches `action_uuid` so hosted slots restore the right icon!)
    if (restoreAutoDef) SettingsManager.restoreDefaultIcon("img_default");
    if (restoreAutoPrs) SettingsManager.restoreDefaultIcon("img_pressed");
}

/**
 * Locks and greys out Search, Category dropdown, Action list, and Set Keybind button
 * once a keybind is saved, preventing accidental edits until the user clicks Clear.
 */
function lockUI() {
    const listContainer = document.getElementById('action-list');
    if (listContainer) listContainer.classList.add('locked-list');
    const searchInput = document.getElementById('action-search');
    if (searchInput) {
        searchInput.disabled = true;
        searchInput.classList.add('locked-control');
        searchInput.blur();
    }
    const catFilter = document.getElementById('category-filter');
    if (catFilter) {
        catFilter.disabled = true;
        catFilter.classList.add('locked-control');
    }
    const btn = document.getElementById('set-action-btn');
    if (btn) btn.disabled = true;
}

function unlockUI() {
    const listContainer = document.getElementById('action-list');
    if (listContainer) listContainer.classList.remove('locked-list');
    const searchInput = document.getElementById('action-search');
    if (searchInput) {
        searchInput.disabled = false;
        searchInput.classList.remove('locked-control');
    }
    const catFilter = document.getElementById('category-filter');
    if (catFilter) {
        catFilter.disabled = false;
        catFilter.classList.remove('locked-control');
    }
    const btn = document.getElementById('set-action-btn');
    if (btn) btn.disabled = false;
}

// Fade background when settings overlay is open.
window.onSettingsOpened = () => {
    const el = document.querySelector('.citizen-container');
    if (el) el.style.opacity = '0.1';
};
window.onSettingsClosed = () => {
    const el = document.querySelector('.citizen-container');
    if (el) el.style.opacity = '1';
};
