/**
 * Start_Game.js
 * 
 * Logic Engine for the Start Star Citizen launcher action.
 * 
 * WHAT DOES THIS DO?
 * Monitors whether Star Citizen is running and previews/copies the exact Wine command
 * resolved from your configured Install Root in Global Settings.
 * 
 * FOR FUTURE AIs:
 * - Polls game status via 'requestGameStatus' and fetches resolved root/wine binary via 'requestPathStatus'.
 * - Synchronizes with StartGameAction in the Rust backend.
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
        // Get existing hardware IDs and global paths.
        websocket.send(JSON.stringify({ event: "getSettings", context: inPropertyInspectorUUID }));
        websocket.send(JSON.stringify({ event: "getGlobalSettings", context: inPropertyInspectorUUID }));
        SettingsManager.sendMessageToPlugin("requestPathStatus");
        
        // Setup initial status and a 3-second refresh loop.
        requestGameStatus();
        setInterval(requestGameStatus, 3000);
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        // didReceiveSettings handles assigned IDs (like STR-00).
        if (data.event === "didReceiveSettings") {
            const s = data.payload.settings;
            lastSettings = s;
            if (s && s.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = s.identifier;
            }
            SettingsManager.updateUI(s);
        }

        if (data.event === "didReceiveGlobalSettings") {
            const gs = data.payload?.settings || {};
            const root = gs.sc_root || gs.scRoot;
            if (root) {
                SC_ROOT = root;
                updatePreview();
            }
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
            if (ev === "updatePathStatus" && pl) {
                if (pl.root !== undefined) SC_ROOT = pl.root;
                if (pl.wine_bin) WINE_BIN = pl.wine_bin;
                updatePreview();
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
let SC_ROOT = "";
let WINE_BIN = "wine";

function getLaunchCommand() {
    if (!SC_ROOT) {
        return "Not configured — set Install Root in Settings → Global";
    }
    const wineQuoted = WINE_BIN === "wine" ? "wine" : `"${WINE_BIN}"`;
    return `env WINEPREFIX="${SC_ROOT}" ${wineQuoted} "C:\\Program Files\\Roberts Space Industries\\RSI Launcher\\RSI Launcher.exe"`;
}

/**
 * Copies the executable Linux command to the clipboard for manual use.
 */
function copyCommand(ev) {
    if (!SC_ROOT) return;
    const cmd = getLaunchCommand();
    navigator.clipboard.writeText(cmd);
    
    const btn = ev?.target;
    if (btn) {
        const oldText = btn.innerText;
        btn.innerText = "COPIED!";
        setTimeout(() => btn.innerText = oldText, 2000);
    }
}

function updatePreview() {
    const preview = document.getElementById('launch-cmd');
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

    if (data.event === "updatePathStatus" && data.payload) {
        if (data.payload.root !== undefined) SC_ROOT = data.payload.root;
        if (data.payload.wine_bin) WINE_BIN = data.payload.wine_bin;
        updatePreview();
    }
});

window.copyCommand = copyCommand;

// Standard dimming when settings are active.
window.onSettingsOpened = () => {
    document.querySelector('.launch-status-container').style.opacity = '0.1';
};
window.onSettingsClosed = () => {
    document.querySelector('.launch-status-container').style.opacity = '1';
};
