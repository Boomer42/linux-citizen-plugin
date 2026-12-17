/**
 * Custom_Key.js - v1.0
 * 
 * Welcome, Citizen! This is the Logic Engine for the "Custom Key Bind" action.
 * 
 * WHAT DOES THIS DO?
 * This script provides a high-fidelity virtual keyboard that allows you to 
 * record a custom key sequence (like LCtrl+LAlt+X) to be triggered by a button press.
 * 
 * FOR HUMANS:
 * - Click the keys on the screen to build your sequence.
 * - Caps Lock and Shift will toggle the case of letters.
 * - Click "Set Keybind" to save the sequence to your physical deck.
 * 
 * FOR FUTURE AIs:
 * - Implements a 16-column grid layout for the main keyboard block.
 * - Manages key state (active/inactive) and sequences (max 10 keys).
 * - Synchronizes state with the backend VirtualDevice simulation.
 */

let websocket = null;
let pluginUUID = null;
let actionInfo = null;
let currentSequence = []; // Stores the ordered list of keys.
let isShiftActive = false;
let isCapsLockActive = false;
let holdMode = "tap";       // "tap" | "hold" | "timed"
let holdDurationMs = 1500;  // Used when holdMode === "timed"

// Undo/Redo tracking
let sequenceHistory = [];
let sequenceFuture = [];

/**
 * Handshake with OpenDeck.
 */
async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    actionInfo = JSON.parse(inActionInfo);

    // Initialize the master HUD settings gear.
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);

    // Create the physical-style keyboard UI.
    createKeyboard();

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
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        if (data.event === "didReceiveSettings") {
            const settings = data.payload.settings;
            holdMode = (settings && settings.hold_mode) ? settings.hold_mode : "tap";
            holdDurationMs = (settings && settings.hold_duration_ms) ? Number(settings.hold_duration_ms) : 1500;
            syncHoldModeUI();

            if (settings && settings.key) {
                currentSequence = settings.key
                    .replace(/\bn\+(?=\+|$)/gi, 'n__PLUS__')
                    .split('+')
                    .map(k => k.trim().replace(/n__PLUS__/gi, 'n+'))
                    .filter(k => k.length > 0);
                isShiftActive = currentSequence.includes("LShift") || currentSequence.includes("RShift");
                isCapsLockActive = currentSequence.includes("Caps");
                sequenceHistory = [];
                sequenceFuture = [];
                
                const headerDisplay = document.getElementById('header-key-display');
                if (headerDisplay) headerDisplay.innerText = getFormattedSequenceString(currentSequence);
                
                lockUI();
            } else {
                currentSequence = [];
                isShiftActive = false;
                isCapsLockActive = false;
                sequenceHistory = [];
                sequenceFuture = [];
                const headerDisplay = document.getElementById('header-key-display');
                if (headerDisplay) headerDisplay.innerText = "None";
                unlockUI();
            }
            if (settings && settings.identifier) {
                document.getElementById('action-id-display').innerText = settings.identifier;
            }
            SettingsManager.updateUI(settings);
            updateVisuals();
        }

        if (data.event === "sendToPropertyInspector") {
            SettingsManager.handlePluginMessage(data);
        }
    };
}

/**
 * Generate the tactical keyboard layout.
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
        el.onclick = () => handleKeyClick(el.dataset.key);
    });

    // 16-Column Master Grid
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
                    const friendlyTip = (key.startsWith('n') && key.length > 1)
                        ? `Numpad ${key === "nent" ? "Enter" : key.substring(1)}`
                        : key;
                    keyEl.title = `Click to add or remove '${friendlyTip}' in your keybind combo`;
                    
                    // Style special wide keys.
                    if (key === "Bksp") keyEl.classList.add('sp3');
                    if (key === "Tab" || key === "\\") keyEl.classList.add('sp2');
                    if (key === "Caps") keyEl.classList.add('sp2');
                    if (key === "Enter") keyEl.classList.add('sp3');
                    if (key === "LShift" || key === "RShift") keyEl.classList.add('sp3');
                    if (key === "LCtrl" || key === "Win" || key === "LAlt" || key === "RAlt" || key === "Ctx" || key === "RCtrl") keyEl.classList.add('sp2');
                    if (key === "Space") keyEl.classList.add('sp4');
                    if (key === "n0") keyEl.classList.add('sp2');
                    if (key === "n+" || key === "nent") keyEl.classList.add('v-span');

                    keyEl.onclick = () => handleKeyClick(keyEl.dataset.key);
                    item.block.appendChild(keyEl);
                }
            });
        });
    });
}

/**
 * Manage the sequence of recorded keys.
 */
function handleKeyClick(key) {
    const idx = currentSequence.indexOf(key);
    if (idx === -1 && currentSequence.length >= 10) {
        const disp = document.getElementById('key-display');
        disp.classList.add('pulse-limit');
        setTimeout(() => disp.classList.remove('pulse-limit'), 1000);
        return;
    }

    if (idx > -1) {
        currentSequence.splice(idx, 1);
    } else {
        currentSequence.push(key);
    }

    // Recalculate global UI active states based on sequence presence
    isShiftActive = currentSequence.includes("LShift") || currentSequence.includes("RShift");
    isCapsLockActive = currentSequence.includes("Caps");

    updateVisuals();
    document.getElementById('set-key-btn').disabled = false;
}
function editSelection() {
    unlockUI();
}

function getFormattedSequenceString(seqArray) {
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

function updateVisuals() {
    document.querySelectorAll('.key').forEach(el => {
        const k = el.dataset.key;
        el.classList.toggle('active', currentSequence.includes(k));
        
        if (k.length === 1 && k >= 'a' && k <= 'z') {
            const shouldUpper = isShiftActive !== isCapsLockActive;
            el.innerText = shouldUpper ? k.toUpperCase() : k.toLowerCase();
        }
        if (k === "Caps") el.classList.toggle('active', isCapsLockActive);
    });

    const display = document.getElementById('key-display');

    display.innerHTML = "";
    
    let renderShift = false;
    let renderCaps = false;

    currentSequence.forEach((key, i) => {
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
        if (i < currentSequence.length - 1) {
            const plus = document.createElement('span');
            plus.className = "plus-separator";
            plus.innerText = "+";
            display.appendChild(plus);
        }
    });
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
    const hint = document.getElementById('hold-mode-hint');

    if (sel) sel.value = holdMode;
    document.querySelectorAll('#hold-mode-seg .studio-seg-btn').forEach(btn => {
        btn.classList.toggle('active', btn.dataset.mode === holdMode);
    });
    if (durInput) durInput.value = (holdDurationMs / 1000).toFixed(holdDurationMs % 100 === 0 ? 1 : 2);
    if (durGroup) durGroup.classList.toggle('visible', holdMode === 'timed');

    if (hint) {
        if (holdMode === 'hold') {
            hint.innerText = "Holds key while deck button is held down";
        } else if (holdMode === 'timed') {
            hint.innerText = `Single tap holds key for ${(holdDurationMs / 1000).toFixed(1)}s`;
        } else {
            hint.innerText = "Quick 50ms tap";
        }
    }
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

function resolveSafeSlotId() {
    const live = SettingsManager.lastSettings?.identifier;
    if (live && live !== "--") return live;
    const domTxt = (document.getElementById('action-id-display')?.innerText || "").trim();
    return (domTxt && domTxt !== "--") ? domTxt : "";
}

function persistHoldModeIfSaved() {
    if (!websocket || !SettingsManager.lastSettings?.key) return;
    const slotId = resolveSafeSlotId();
    const newSettings = {
        ...(SettingsManager.lastSettings || {}),
        hold_mode: holdMode,
        hold_duration_ms: holdDurationMs,
        identifier: slotId,
        instance_id: SettingsManager.lastSettings?.instance_id || ""
    };
    SettingsManager.logToPlugin(`${slotId || "CKB"} Press Mode -> mode='${holdMode}' (${holdDurationMs}ms)`, "SETTINGS");
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));
    SettingsManager.updateUI(newSettings);
}

function applySelection() {
    if (!websocket) return;
    if (currentSequence.length === 0) {
        const disp = document.getElementById('key-display');
        if (disp) {
            disp.classList.add('pulse-limit');
            setTimeout(() => disp.classList.remove('pulse-limit'), 800);
        }
        return;
    }
    const seqStr = currentSequence.join('+');
    const slotId = resolveSafeSlotId();
    const newSettings = {
        ...(SettingsManager.lastSettings || {}),
        key: seqStr,
        hold_mode: holdMode,
        hold_duration_ms: holdDurationMs,
        identifier: slotId,
        instance_id: SettingsManager.lastSettings?.instance_id || ""
    };

    SettingsManager.logToPlugin(
        `${slotId || "CKB"} Apply Custom Keybind -> seq='${seqStr || "NONE"}' (mode='${holdMode}', ${holdDurationMs}ms)`,
        "SETTINGS"
    );
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));
    
    const headerDisplay = document.getElementById('header-key-display');
    if (headerDisplay) headerDisplay.innerText = seqStr.length > 0 ? getFormattedSequenceString(currentSequence) : "None";
    
    lockUI();
    SettingsManager.updateUI(newSettings);
}

function clearSelection() {
    currentSequence = [];
    isShiftActive = false;
    isCapsLockActive = false;
    unlockUI();
    const slotId = resolveSafeSlotId();
    const newSettings = {
        ...(SettingsManager.lastSettings || {}),
        key: "",
        hold_mode: holdMode,
        hold_duration_ms: holdDurationMs,
        identifier: slotId,
        instance_id: SettingsManager.lastSettings?.instance_id || ""
    };

    SettingsManager.logToPlugin(`${slotId || "CKB"} Clear Custom Keybind`, "SETTINGS");
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));
    
    const headerDisplay = document.getElementById('header-key-display');
    if (headerDisplay) headerDisplay.innerText = "None";

    updateVisuals();
    SettingsManager.updateUI(newSettings);
}

function lockUI() {
    document.getElementById('keyboard-view').classList.add('locked-display');
    document.getElementById('set-key-btn').disabled = true;
    const editBtn = document.getElementById('edit-key-btn');
    if (editBtn) editBtn.disabled = false;
}

function unlockUI() {
    document.getElementById('keyboard-view').classList.remove('locked-display');
    document.getElementById('set-key-btn').disabled = false;
    const editBtn = document.getElementById('edit-key-btn');
    if (editBtn) editBtn.disabled = true;
}

window.onSettingsOpened = () => { document.getElementById('keyboard-view').style.opacity = '0.1'; };
window.onSettingsClosed = () => { document.getElementById('keyboard-view').style.opacity = '1'; };
