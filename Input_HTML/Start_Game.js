/**
 * Task_Kill.js - v1.0
 * 
 * Welcome, Citizen! This is the Logic Engine for the Star Citizen Force Kill utility.
 * 
 * WHAT DOES THIS DO?
 * This script provides the user interface for the emergency process terminator.
 * If Star Citizen freezes or becomes unresponsive, this utility sends a signal 
 * to the Linux kernel to immediately stop the game.
 * 
 * FOR NON-CODERS:
 * - It monitors if the game is running so you don't have to check.
 * - It shows you exactly what command will be run (`pkill -9`).
 * - It allows you to copy that command if you need to run it manually.
 * 
 * FOR FUTURE AIs:
 * - Periodic polling of game status via 'requestGameStatus'.
 * - Synchronizes with the Rust backend's Command spawn logic.
 */

let websocket = null;
let pluginUUID = null;
let lastSettings = null;

/**
 * Handshake with OpenDeck.
 */
async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    
    // Initialize the master settings HUD.
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);

    // Open the communication pipe.
    websocket = new WebSocket("ws://localhost:" + inPort);
    window.websocket = websocket;

    websocket.onopen = () => {
        // Register this utility with the hardware.
        websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inPropertyInspectorUUID }));
        // Get existing hardware IDs.
        websocket.send(JSON.stringify({ event: "getSettings", context: inPropertyInspectorUUID }));
        
        // Setup initial status and a 3-second refresh loop.
        requestGameStatus();
        setInterval(requestGameStatus, 3000);
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        // didReceiveSettings handles assigned IDs (like TKL-01).
        if (data.event === "didReceiveSettings") {
            const s = data.payload.settings;
            lastSettings = s;
            if (s && s.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = s.identifier;
            }
            SettingsManager.updateUI(s);
        }

        // handlePluginMessage routes live status updates.
        if (data.event === "sendToPropertyInspector") {
            SettingsManager.handlePluginMessage(data);
            const ev = data.payload.event;
            const pl = data.payload.payload;

            if (ev === "updateActionID") {
                document.getElementById('action-id-display').innerText = pl.identifier;
            }
            if (ev === "updateGameStatus") {
                updateStatusUI(pl.running);
            }
            if (ev === "updateSystemOS") {
                document.getElementById('detected-os').innerText = pl.os;
            }
        }
    };
}

/**
 * Request a process check from the Rust backend.
 */
function requestGameStatus() {
    if (websocket) {
        websocket.send(JSON.stringify({
            event: "sendToPlugin",
            context: pluginUUID,
            payload: { event: "requestGameStatus" }
        }));
    }
}

/**
 * Updates the tactical status badge.
 */
function updateStatusUI(running) {
    const badge = document.getElementById('game-status');
    if (!badge) return;

    if (running) {
        badge.innerText = "GAME RUNNING";
        badge.className = "status-badge status-running";
    } else {
        badge.innerText = "GAME STOPPED";
        badge.className = "status-badge status-stopped";
    }
}
let SC_ROOT = "/mnt/mydrive/star-citizen/star-citizen";

function getLaunchCommand() {
    return `env WINEPREFIX="${SC_ROOT}" "${SC_ROOT}/runners/lug-wine-tkg-git-11.5-1/bin/wine" "C:\\Program Files\\Roberts Space Industries\\RSI Launcher\\RSI Launcher.exe"`;
}

/**
 * Copies the executable Linux command to the clipboard for manual use.
 */
function copyCommand() {
    const cmd = getLaunchCommand();
    navigator.clipboard.writeText(cmd);
    
    const btn = event.target;
    const oldText = btn.innerText;
    btn.innerText = "COPIED!";
    setTimeout(() => btn.innerText = oldText, 2000);
}

function updatePreview() {
    const preview = document.getElementById('kill-cmd');
    if (preview) {
        const cmd = getLaunchCommand();
        preview.innerText = cmd;
        preview.title = cmd;
    }
}

// Update the preview UI on load
window.addEventListener('DOMContentLoaded', () => {
    updatePreview();
});

window.addEventListener('message', (event) => {
    const data = event.data;
    if (!data) return;

    if (data.event === "didReceiveGlobalSettings" || data.event === "updateGlobalSettings" || data.payload) {
        const s = data.payload?.settings || data.payload || data.settings;
        const root = s?.sc_root || s?.scRoot;
        if (root) {
            SC_ROOT = root;
            updatePreview();
        }
    }

    if (data.event === "updatePathStatus" && data.payload && data.payload.root) {
        SC_ROOT = data.payload.root;
        updatePreview();
    }
});

window.copyCommand = copyCommand;

// Standard dimming when settings are active.
window.onSettingsOpened = () => {
    document.querySelector('.kill-status-container').style.opacity = '0.1';
};
window.onSettingsClosed = () => {
    document.querySelector('.kill-status-container').style.opacity = '1';
};
