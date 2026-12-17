/**
 * Start_Game.js — Start Star Citizen Launcher Action UI (`STR-##`)
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * Monitors whether RSI Launcher or Star Citizen is running, shows the exact Wine launch command
 * discovered from your Global Settings Install Root, and lets you customize or reset the command
 * inline (for Lutris, LUG Helper, Bottles, Steam/Proton, or gamemoderun).
 *
 * FOR FUTURE AIs:
 * - Polls status via `requestGameStatus` and resolved root/Wine binary via `requestPathStatus`.
 * - Always merges `SettingsManager.lastSettings` on `setSettings` so custom icons are never wiped.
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
        
        // didReceiveSettings handles assigned IDs (like STR-00) and saved custom launch command.
        if (data.event === "didReceiveSettings") {
            const s = data.payload.settings || {};
            lastSettings = s;
            CUSTOM_CMD = (s.custom_command || "").trim();
            AUTO_END = s.auto_end_when_running !== false;
            if (s.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = s.identifier;
            }
            SettingsManager.updateUI(s);
            updatePreview();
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
                updateStatusUI(pl.running, pl.launcher_running);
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
function updateStatusUI(running, launcherRunning = false) {
    LAST_GAME_RUNNING = !!running;
    LAST_LAUNCHER_RUNNING = !!launcherRunning;
    const badge = document.getElementById('game-status');
    if (!badge) return;

    if (running) {
        badge.innerText = AUTO_END ? "RUNNING — PRESS TO END" : "GAME RUNNING";
        badge.className = AUTO_END ? "status-badge status-stopped" : "status-badge status-running";
    } else if (launcherRunning) {
        badge.innerText = "LAUNCHER RUNNING";
        badge.className = "status-badge status-launcher";
    } else {
        badge.innerText = "GAME STOPPED";
        badge.className = "status-badge status-stopped";
    }
}
let SC_ROOT = "";
let WINE_BIN = "wine";
let CUSTOM_CMD = "";
let AUTO_END = true;
let LAST_GAME_RUNNING = false;
let LAST_LAUNCHER_RUNNING = false;

function onAutoEndChanged(checked) {
    AUTO_END = !!checked;
    const merged = {
        ...(SettingsManager.lastSettings || lastSettings || {}),
        custom_command: CUSTOM_CMD,
        auto_end_when_running: AUTO_END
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
    const id = merged.identifier || "STR-00";
    if (typeof SettingsManager.logToPlugin === "function") {
        SettingsManager.logToPlugin(
            `${id} Auto-switch to End SC -> ${AUTO_END ? "ON" : "OFF"}`,
            "SETTINGS",
            "INFO"
        );
    }
    updatePreview();
    updateStatusUI(LAST_GAME_RUNNING, LAST_LAUNCHER_RUNNING);
}
window.onAutoEndChanged = onAutoEndChanged;

function getAutoLaunchCommand() {
    if (!SC_ROOT) {
        return "";
    }
    const wineQuoted = WINE_BIN === "wine" ? "wine" : `"${WINE_BIN}"`;
    return `env WINEPREFIX="${SC_ROOT}" ${wineQuoted} "C:\\Program Files\\Roberts Space Industries\\RSI Launcher\\RSI Launcher.exe"`;
}

function getEffectiveLaunchCommand() {
    return CUSTOM_CMD || getAutoLaunchCommand();
}

/**
 * Persists the edited launch command while preserving icons & instance metadata.
 * FOR FUTURE AIs: Always merge from `SettingsManager.lastSettings` so custom icons are never wiped!
 */
function saveCustomCommand(rawValue) {
    const trimmed = (rawValue || "").trim();
    const autoCmd = getAutoLaunchCommand();
    const nextCustom = (trimmed && trimmed !== autoCmd) ? trimmed : "";
    if (nextCustom === CUSTOM_CMD) {
        updatePreview();
        return;
    }
    CUSTOM_CMD = nextCustom;

    const merged = {
        ...(SettingsManager.lastSettings || lastSettings || {}),
        custom_command: CUSTOM_CMD,
        auto_end_when_running: AUTO_END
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

    const id = merged.identifier || "STR-00";
    if (typeof SettingsManager.logToPlugin === "function") {
        SettingsManager.logToPlugin(
            CUSTOM_CMD
                ? `${id} saved custom Launch Command: ${CUSTOM_CMD}`
                : `${id} reset Launch Command to Auto`,
            "SETTINGS",
            "INFO"
        );
    }

    updatePreview();
    const input = document.getElementById('launch-cmd');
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
 * Copies the active Linux launch command to the clipboard for manual testing.
 */
function copyCommand(ev) {
    const input = document.getElementById('launch-cmd');
    const cmd = (input ? input.value.trim() : "") || getEffectiveLaunchCommand();
    if (!cmd) return;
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

function updatePreview() {
    const input = document.getElementById('launch-cmd');
    const tag = document.getElementById('cmd-mode-tag');
    const resetBtn = document.getElementById('reset-cmd-btn');
    const cmd = getEffectiveLaunchCommand();
    if (input && document.activeElement !== input) {
        input.value = cmd;
        input.title = cmd
            ? `Editable Star Citizen launch command (current: ${cmd}). Leave default to auto-detect Wine/LUG/Lutris.`
            : "Set Install Root in Global Settings or type a custom launch command (e.g. lutris lutris:rungame/star-citizen)";
    }
    if (tag) {
        tag.innerText = CUSTOM_CMD ? "Custom" : "Auto";
        tag.className = CUSTOM_CMD ? "cmd-mode-tag custom" : "cmd-mode-tag";
    }
    if (resetBtn) {
        resetBtn.disabled = !CUSTOM_CMD;
    }
    const autoChk = document.getElementById('auto-end-chk');
    if (autoChk) autoChk.checked = AUTO_END;
    const pill = document.getElementById('auto-end-pill');
    if (pill) {
        pill.innerText = AUTO_END ? "Smart Key" : "Launch Only";
        pill.className = AUTO_END ? "auto-end-pill" : "auto-end-pill off";
    }
    const desc = document.getElementById('action-desc');
    if (desc) {
        desc.innerHTML = AUTO_END
            ? 'Press to launch <b>Star Citizen</b> (single-instance safe). While running, this key morphs into <b>End Star Citizen</b>.'
            : 'Launches <b>Star Citizen</b> via your detected Wine prefix or custom command — single-instance guard prevents duplicate launches.';
    }
}

// Wire Enter/blur auto-save and initial preview on load
window.addEventListener('DOMContentLoaded', () => {
    const input = document.getElementById('launch-cmd');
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
    updatePreview();
});

window.resetCommand = resetCommand;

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
