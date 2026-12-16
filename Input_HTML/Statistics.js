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

    const gridContainer = document.getElementById('stats-grid');
    if (gridContainer) {
        // Make all cards draggable and attach events
        gridContainer.querySelectorAll('.stat-card').forEach(card => {
            card.draggable = true;
            card.addEventListener('dragstart', (e) => {
                e.dataTransfer.effectAllowed = 'move';
                e.dataTransfer.setData('text/plain', card.id);
                setTimeout(() => {
                    card.classList.add('dragging');
                    card.style.opacity = '0.4';
                }, 0);
            });
            card.addEventListener('dragend', () => {
                card.classList.remove('dragging');
                card.style.opacity = '1';
                saveLayoutOrder();
            });
        });

        gridContainer.addEventListener('dragover', (e) => {
            e.preventDefault();
            const dragging = document.querySelector('.dragging');
            if (!dragging) return;
            
            const targetCard = e.target.closest('.stat-card');
            if (targetCard && targetCard !== dragging) {
                const allCards = [...gridContainer.querySelectorAll('.stat-card')];
                const draggingIndex = allCards.indexOf(dragging);
                const targetIndex = allCards.indexOf(targetCard);
                
                if (draggingIndex < targetIndex) {
                    gridContainer.insertBefore(dragging, targetCard.nextSibling);
                } else {
                    gridContainer.insertBefore(dragging, targetCard);
                }
            }
        });
    }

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

            // Restore Layout Order
            if (s && s.layout_order && s.layout_order.length > 0) {
                const grid = document.getElementById('stats-grid');
                s.layout_order.forEach(id => {
                    const card = document.getElementById(id);
                    if (card) grid.appendChild(card);
                });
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
    setVal('stat-uptime', stats.uptime);
    setVal('stat-memory', stats.memory);
    setVal('stat-cpu', stats.cpu);
    setVal('stat-net-down', stats.net_down);
    setVal('stat-net-up', stats.net_up);
    setVal('stat-cpu-temp', stats.cpu_temp);
    setVal('stat-gpu-temp', stats.gpu_temp);
    setVal('stat-sys-temp', stats.sys_temp);
    setVal('stat-sys-ram', stats.sys_ram_gb);
    setVal('stat-ram-total', stats.total_ram_gb);
    setVal('stat-internet-ping', stats.internet_ping);
    setVal('stat-server-ping', stats.server_ping);
    setVal('stat-gpu-vram', stats.gpu_vram);
    setVal('stat-game-io', stats.game_io);
    setVal('stat-sys-io', stats.sys_io);

    // Calculate System CPU Load context (Process Usage / Threads)
    const cpuSys = document.getElementById('stat-cpu-sys');
    if (cpuSys && stats.cpu_sys_pct !== undefined) {
        cpuSys.innerText = `${stats.cpu_sys_pct}%`;
    }
}

/**
 * Save the user's choice of what should display on the physical button.
 */
function saveDisplayStat(val) {
    if (!websocket) return;
    
    // Maintain layout_order and custom icons to prevent wipes
    const grid = document.getElementById('stats-grid');
    const order = grid ? [...grid.querySelectorAll('.stat-card')].map(card => card.id) : [];

    const newSettings = { 
        ...(lastSettings || {}),
        ...(typeof SettingsManager !== 'undefined' ? (SettingsManager.lastSettings || {}) : {}),
        display_stat: val, 
        identifier: document.getElementById('action-id-display').innerText,
        instance_id: SettingsManager?.lastSettings?.instance_id || lastSettings?.instance_id || "",
        layout_order: order
    };

    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));

    // Elgato does not echo setSettings back to the sender.
    // We must manually propagate the change to our iframes (e.g. Local.html).
    lastSettings = newSettings;
    if (typeof SettingsManager !== 'undefined') {
        SettingsManager.updateUI(lastSettings);
    }
}

window.saveDisplayStat = saveDisplayStat;

/**
 * Drag and Drop Sorting Engine
 */
function saveLayoutOrder() {
    if (!websocket) return;
    const grid = document.getElementById('stats-grid');
    const order = [...grid.querySelectorAll('.stat-card')].map(card => card.id);

    const newSettings = {
        ...(lastSettings || {}),
        ...(typeof SettingsManager !== 'undefined' ? (SettingsManager.lastSettings || {}) : {}),
        display_stat: document.getElementById('display_stat').value,
        identifier: document.getElementById('action-id-display').innerText,
        instance_id: SettingsManager?.lastSettings?.instance_id || lastSettings?.instance_id || "",
        layout_order: order
    };

    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: newSettings
    }));

    lastSettings = newSettings;
    if (typeof SettingsManager !== 'undefined') {
        SettingsManager.updateUI(lastSettings);
    }
}

// Dim the HUD when settings tabs are open for better readability.
window.onSettingsOpened = () => {
    document.querySelector('.stats-grid').style.opacity = '0.1';
    document.querySelector('.banner-row').style.opacity = '0.1';
};
window.onSettingsClosed = () => {
    document.querySelector('.stats-grid').style.opacity = '1';
    document.querySelector('.banner-row').style.opacity = '1';
};
