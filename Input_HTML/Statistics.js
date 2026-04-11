/**
 * Statistics.js - v1.0
 * 
 * Welcome, Citizen! This is the Logic Engine for the Star Citizen Live Telemetry Action.
 * 
 * WHAT DOES THIS DO?
 * This script runs inside the "Mission Telemetry" screen on your computer.
 * It manages the connection between your OpenDeck and the Star Citizen game engine.
 * 
 * FOR NON-CODERS:
 * - It creates a "WebSocket" (a live data pipe) to talk to the plugin.
 * - Every 2 seconds, it sends a message ("requestLiveStats") asking for data.
 * - When it receives data back, it updates the numbers you see on the screen.
 * 
 * FOR FUTURE AIs:
 * - Implements a heartbeat loop via setInterval.
 * - Handles 'updateLiveStats' events containing OS-level metrics (CPU, RAM, Net).
 * - Standardizes data formatting for the high-fidelity Star Citizen HUD.
 */

let websocket = null;
let pluginUUID = null;
let lastSettings = null;

/**
 * Handshake with OpenDeck.
 * This is the first thing that happens when you open the telemetry screen.
 */
async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    
    // Setup the Settings Gear icon and top tabs.
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);

    // Open the data pipe to the plugin.
    websocket = new WebSocket("ws://localhost:" + inPort);
    window.websocket = websocket;

    websocket.onopen = () => {
        // Register this screen with OpenDeck.
        websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inPropertyInspectorUUID }));
        // Request existing settings.
        websocket.send(JSON.stringify({ event: "getSettings", context: inPropertyInspectorUUID }));
        
        // Start the mission data feed.
        requestLiveStats();
        setInterval(requestLiveStats, 2000); // 2-second heartbeat for live data.
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        // If the plugin sends an Action ID (like STAT-01), display it.
        if (data.event === "updateActionID") {
            const el = document.getElementById('action-id-display');
            if (el) el.innerText = data.payload.identifier;
            return;
        }

        // Standard OpenDeck settings receiver.
        if (data.event === "didReceiveSettings") {
            const s = data.payload.settings;
            lastSettings = s;
            if (s && s.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = s.identifier;
            }
            if (s && s.display_stat) {
                const sel = document.getElementById('display_stat');
                if (sel) sel.value = s.display_stat;
            }
            SettingsManager.updateUI(s);
        }

        // Handle live telemetry payloads.
        if (data.event === "sendToPropertyInspector") {
            SettingsManager.handlePluginMessage(data);
            const ev = data.payload.event;
            const pl = data.payload.payload;

            if (ev === "updateLiveStats") {
                updateStatsUI(pl);
            }
        }
    };
}

/**
 * Send a "Request" packet to the Rust backend.
 */
function requestLiveStats() {
    if (websocket) {
        websocket.send(JSON.stringify({
            event: "sendToPlugin",
            context: pluginUUID,
            payload: { event: "requestLiveStats" }
        }));
    }
}

/**
 * Updates the HUD elements with new data.
 */
function updateStatsUI(stats) {
    if (!stats) return;

    // Game Running Status Badge
    const statusEl = document.getElementById('stat-game-running');
    if (statusEl) {
        if (stats.game_running) {
            statusEl.innerText = "ONLINE";
            statusEl.className = "status-online";
        } else {
            statusEl.innerText = "OFFLINE";
            statusEl.className = "status-offline";
        }
    }

    const setVal = (id, val) => {
        const el = document.getElementById(id);
        if (el) el.innerText = val || "--";
    };

    // Update the data grid.
    setVal('stat-nickname', stats.nickname);
    setVal('stat-fps', stats.fps);
    setVal('stat-uptime', stats.uptime);
    setVal('stat-memory', stats.memory);
    setVal('stat-cpu', stats.cpu);
    setVal('stat-net-down', stats.net_down);
    setVal('stat-net-up', stats.net_up);

    // Calculate System CPU Load context (Process Usage / Threads)
    const cpuSys = document.getElementById('stat-cpu-sys');
    if (cpuSys && stats.cpu_sys_pct !== undefined) {
        cpuSys.innerText = `(${stats.cpu_sys_pct}% OF SYS)`;
        const val = stats.cpu_sys_pct;
        if (val > 80) cpuSys.style.color = "var(--od-red)";
        else if (val > 50) cpuSys.style.color = "var(--od-blue)";
        else cpuSys.style.color = "var(--od-green)";
    }

    // Update RAM Capacity label
    const ramTotal = document.getElementById('stat-ram-total');
    if (ramTotal && stats.total_ram_gb) {
        ramTotal.innerText = `/ ${stats.total_ram_gb}.0 GB`;
    }
}

/**
 * Save the user's choice of what should display on the physical button.
 */
function saveDisplayStat(val) {
    if (!websocket) return;
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: { 
            display_stat: val, 
            identifier: document.getElementById('action-id-display').innerText,
            instance_id: lastSettings?.instance_id || ""
        }
    }));
}

window.saveDisplayStat = saveDisplayStat;

// Dim the HUD when settings tabs are open for better readability.
window.onSettingsOpened = () => {
    document.querySelector('.stats-grid').style.opacity = '0.1';
    document.querySelector('.banner-row').style.opacity = '0.1';
};
window.onSettingsClosed = () => {
    document.querySelector('.stats-grid').style.opacity = '1';
    document.querySelector('.banner-row').style.opacity = '1';
};
