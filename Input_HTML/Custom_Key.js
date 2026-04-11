/**
 * Custom_Key.js - v1.0
 * 
 * Welcome, Citizen! This is the Logic Engine for the "Custom Key Bind" action.
 * 
 * WHAT DOES THIS DO?
 * This script provides a high-fidelity virtual keyboard that allows you to 
 * record a custom key sequence (like LCtrl+LAlt+X) to be triggered by a button press.
 * 
 * FOR NON-CODERS:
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
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        if (data.event === "didReceiveSettings") {
            const settings = data.payload.settings;
            if (settings && settings.key) {
                currentSequence = settings.key.split('+').filter(k => k.length > 0);
                lockUI();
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
            ["Prt", "Scr", "Pse"], ["gap", "gap", "gap"],
            ["Ins", "Hm", "PgU"], ["Del", "End", "PgD"],
            ["gap", "gap", "gap"], ["gap", "↑", "gap"], ["←", "↓", "→"]
        ]},
        { block: numpadBlock, rows: [
            ["Num", "n/", "n*", "n-"], ["n7", "n8", "n9", "n+"],
            ["n4", "n5", "n6", "v-span"], ["n1", "n2", "n3", "nent"], ["n0", "n.", "v-span"]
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
                    keyEl.dataset.key = key;
                    keyEl.innerText = key.replace('n', '');
                    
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

                    keyEl.onclick = () => handleKeyClick(key);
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
    // Toggle Casing keys.
    if (key === "LShift" || key === "RShift") { isShiftActive = !isShiftActive; updateVisuals(); return; }
    if (key === "Caps") { isCapsLockActive = !isCapsLockActive; updateVisuals(); return; }

    const idx = currentSequence.indexOf(key);
    if (idx > -1) {
        currentSequence.splice(idx, 1); // Deselect.
    } else {
        if (currentSequence.length >= 10) {
            // Pulse the display to warn about the 10-key limit.
            const disp = document.getElementById('current-key-display');
            disp.classList.add('pulse-limit');
            setTimeout(() => disp.classList.remove('pulse-limit'), 1000);
            return;
        }
        currentSequence.push(key);
    }
    updateVisuals();
    document.getElementById('set-key-btn').disabled = false;
}

/**
 * Update the visual keyboard and the sequence display readout.
 */
function updateVisuals() {
    // Update key highlight states.
    document.querySelectorAll('.key').forEach(el => {
        const k = el.dataset.key;
        el.classList.toggle('active', currentSequence.includes(k));
        
        // Handle Casing logic: Shift + CapsLock XOR.
        if (k.length === 1 && k >= 'a' && k <= 'z') {
            const shouldUpper = isShiftActive !== isCapsLockActive;
            el.innerText = shouldUpper ? k.toUpperCase() : k.toLowerCase();
        }
        if (k === "LShift" || k === "RShift") el.classList.toggle('active', isShiftActive);
        if (k === "Caps") el.classList.toggle('active', isCapsLockActive);
    });

    // Update the visual sequence readout at the bottom.
    const display = document.getElementById('current-key-display');
    display.innerHTML = "";
    currentSequence.forEach((key, i) => {
        const cap = document.createElement('span');
        cap.className = "key-cap";
        cap.innerText = key.replace(/^n/, '');
        display.appendChild(cap);
        if (i < currentSequence.length - 1) {
            const plus = document.createElement('span');
            plus.className = "plus-separator";
            plus.innerText = "+";
            display.appendChild(plus);
        }
    });
}

function applySelection() {
    if (!websocket) return;
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: { 
            key: currentSequence.join('+'),
            identifier: document.getElementById('action-id-display').innerText,
            instance_id: SettingsManager.lastSettings?.instance_id || ""
        }
    }));
    lockUI();
}

function clearSelection() {
    currentSequence = [];
    unlockUI();
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: { key: "", identifier: document.getElementById('action-id-display').innerText }
    }));
    updateVisuals();
}

function lockUI() {
    document.getElementById('keyboard-view').classList.add('locked-display');
    document.getElementById('set-key-btn').disabled = true;
}

function unlockUI() {
    document.getElementById('keyboard-view').classList.remove('locked-display');
    document.getElementById('set-key-btn').disabled = false;
}

window.onSettingsOpened = () => { document.getElementById('keyboard-view').style.opacity = '0.1'; };
window.onSettingsClosed = () => { document.getElementById('keyboard-view').style.opacity = '1'; };
