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
 * FOR HUMANS:
 * - It monitors if the game is running so you don't have to check.
 * - It shows you exactly what command will be run (`pkill -9`).
 * - It allows you to copy that command if you need to run it manually.
 * 
 * FOR FUTURE AIs:
 * - Periodic polling of game status via 'requestGameStatus'.
 * - Synchronizes with the Rust backend's Command spawn logic.
 */

const DEFAULT_KILL_CMD = "pkill -9 -if 'StarCitizen\\.exe'";
let websocket = null;
let pluginUUID = null;
let lastSettings = null;
let CUSTOM_CMD = "";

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
        
        // didReceiveSettings handles assigned IDs (like FKG-01) and saved custom kill command.
        if (data.event === "didReceiveSettings") {
            const s = data.payload.settings || {};
            lastSettings = s;
            CUSTOM_CMD = (s.custom_command || "").trim();
            if (s.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = s.identifier;
            }
            SettingsManager.updateUI(s);
            updateKillPreview();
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

function updateKillPreview() {
    const input = document.getElementById('kill-cmd');
    const tag = document.getElementById('cmd-mode-tag');
    const resetBtn = document.getElementById('reset-cmd-btn');
    const effective = CUSTOM_CMD || DEFAULT_KILL_CMD;
    if (input && document.activeElement !== input) {
        input.value = effective;
        input.title = `Editable shell command run when End Star Citizen is pressed (current: ${effective}). Click Reset to restore default.`;
    }
    if (tag) {
        tag.innerText = CUSTOM_CMD ? "Custom" : "Default";
        tag.className = CUSTOM_CMD ? "cmd-mode-tag custom" : "cmd-mode-tag";
    }
    if (resetBtn) {
        resetBtn.disabled = !CUSTOM_CMD;
    }
}

/**
 * Persists the edited kill command while preserving icons & instance metadata.
 * FOR FUTURE AIs: Always merge from `SettingsManager.lastSettings` so custom icons are never wiped!
 */
function saveCustomCommand(rawValue) {
    const trimmed = (rawValue || "").trim();
    const nextCustom = (trimmed && trimmed !== DEFAULT_KILL_CMD) ? trimmed : "";
    if (nextCustom === CUSTOM_CMD) {
        updateKillPreview();
        return;
    }
    CUSTOM_CMD = nextCustom;

    const merged = {
        ...(SettingsManager.lastSettings || lastSettings || {}),
        custom_command: CUSTOM_CMD
    };
    lastSettings = merged;
    SettingsManager.updateUI(merged);

    if (websocket && websocket.readyState === WebSocket.OPEN) {
        websocket.send(JSON.stringify({
            event: "setSettings",
            context: pluginUUID,
            payload: merged
        }));
    }

    const id = merged.identifier || "FKG-00";
    if (typeof SettingsManager.logToPlugin === "function") {
        SettingsManager.logToPlugin(
            CUSTOM_CMD
                ? `${id} saved custom End Star Citizen command: ${CUSTOM_CMD}`
                : `${id} reset End Star Citizen command to Default`,
            "SETTINGS",
            "INFO"
        );
    }

    updateKillPreview();
    const input = document.getElementById('kill-cmd');
    if (input) {
        input.classList.add('saved-flash');
        setTimeout(() => input.classList.remove('saved-flash'), 900);
    }
}

function resetCommand() {
    saveCustomCommand("");
}

function copyTextSafe(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
        return navigator.clipboard.writeText(text).catch(() => fallbackCopy(text));
    }
    return Promise.resolve(fallbackCopy(text));
}

function fallbackCopy(text) {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.focus();
    ta.select();
    try { document.execCommand('copy'); } catch (_) {}
    document.body.removeChild(ta);
}

/**
 * Copies the active Linux kill command to the clipboard for manual use.
 */
function copyCommand(ev) {
    const input = document.getElementById('kill-cmd');
    const cmd = (input ? input.value.trim() : "") || CUSTOM_CMD || DEFAULT_KILL_CMD;
    copyTextSafe(cmd);
    
    const btn = ev?.target;
    if (btn) {
        const oldText = btn.innerText;
        btn.innerText = "COPIED!";
        btn.style.color = "var(--od-green)";
        setTimeout(() => {
            btn.innerText = oldText;
            btn.style.color = "";
        }, 1500);
    }
}

window.addEventListener('DOMContentLoaded', () => {
    const input = document.getElementById('kill-cmd');
    if (input) {
        input.addEventListener('keydown', (e) => {
            if (e.key === 'Enter') {
                e.preventDefault();
                saveCustomCommand(input.value);
                input.blur();
            }
        });
        input.addEventListener('blur', () => {
            saveCustomCommand(input.value);
        });
    }
    updateKillPreview();
});

window.copyCommand = copyCommand;
window.resetCommand = resetCommand;

// Standard dimming when settings are active.
window.onSettingsOpened = () => {
    document.querySelector('.kill-status-container').style.opacity = '0.1';
};
window.onSettingsClosed = () => {
    document.querySelector('.kill-status-container').style.opacity = '1';
};
