/**
 * Statistics.js - v1.0
 * 
 * Welcome, Citizen! This is the Logic Engine for the Star Citizen Live Telemetry Action.
 * 
 * WHAT DOES THIS DO?
 * This script runs inside the "Mission Telemetry" screen on your computer.
 * It manages the connection between your OpenDeck and the Star Citizen game engine.
 * 
 * FOR HUMANS:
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
        gridContainer.querySelectorAll('.stat-card').forEach(card => {
            card.draggable = false;
            const isDual = !!card.dataset.statAlt;
            card.title = isDual
                ? "Click to show GPU Temp or GPU Load on this Stream Deck key (click Temp or Load directly, or click again to toggle) • Drag to reorder"
                : "Click to show this stat on your Stream Deck key • Drag to reorder";
            card.addEventListener('click', (e) => {
                // Direct segment click (e.g., GPU Temp vs GPU Load on the dual GPU card)
                const seg = e.target.closest('[data-pick-stat]');
                if (seg && seg.dataset.pickStat) {
                    saveDisplayStat(seg.dataset.pickStat);
                    return;
                }
                const primary = card.dataset.stat;
                const alt = card.dataset.statAlt;
                if (!primary) return;
                const current = document.getElementById('display_stat')?.value || lastSettings?.display_stat || "None";
                if (alt && current === primary) {
                    saveDisplayStat(alt);
                } else {
                    saveDisplayStat(primary);
                }
            });
        });
        if (window.SmoothDrag && typeof window.SmoothDrag.enableReorder === 'function') {
            window.SmoothDrag.enableReorder(gridContainer, {
                itemSelector: '.stat-card',
                onCommit: () => saveLayoutOrder()
            });
        }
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

        // Standard OpenDeck settings receiver.
        if (data.event === "didReceiveSettings") {
            const s = data.payload.settings;
            lastSettings = s;
            if (s && s.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = s.identifier;
            }
            const activeStat = (s && s.display_stat) ? (s.display_stat === "CPU Temp" ? "CPUTemp" : s.display_stat) : "None";
            const sel = document.getElementById('display_stat');
            if (sel) sel.value = activeStat;
            syncActiveStatCard(activeStat);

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

            if (ev === "updateActionID" && pl && pl.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = pl.identifier;
                if (SettingsManager.lastSettings) SettingsManager.lastSettings.identifier = pl.identifier;
            } else if (ev === "updateLiveStats") {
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
    setVal('stat-gpu-load', stats.gpu_load);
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

    // Apply thermal, load, RAM/VRAM, and ping alert colors (Cyan -> Amber -> Red)
    const alerts = stats.alerts || {};
    const rank = (lvl) => (lvl === "crit" ? 2 : lvl === "warn" ? 1 : 0);
    const maxLevel = (a, b) => (rank(a) >= rank(b) ? a : b);
    const setCardAlert = (cardId, level) => {
        const card = document.getElementById(cardId);
        if (!card) return;
        card.classList.remove('alert-warn', 'alert-crit');
        if (level === 'warn') card.classList.add('alert-warn');
        else if (level === 'crit') card.classList.add('alert-crit');
    };

    setCardAlert('card-ram', alerts.ram);
    setCardAlert('card-cpu-temp', alerts.cpu_temp);
    setCardAlert('card-sys-temp', alerts.sys_temp);
    setCardAlert('card-gpu-temp', maxLevel(alerts.gpu_temp, alerts.gpu_load));
    setCardAlert('card-gpu-vram', alerts.gpu_vram);
    setCardAlert('card-cpu', alerts.cpu);
    setCardAlert('card-internet-ping', alerts.internet_ping);
    setCardAlert('card-server-ping', alerts.server_ping);
}

/**
 * Highlights whichever telemetry card is currently painted onto the physical Stream Deck key
 * with our signature Glow Green `ON KEY` indicator (and highlights Temp vs Load on the dual GPU card).
 *
 * FOR HUMANS:
 * Shows you at a glance which metric is currently active on your Stream Deck key—and clicking
 * any square immediately switches your key to that metric!
 */
function syncActiveStatCard(displayStat) {
    const val = displayStat === "CPU Temp" ? "CPUTemp" : (displayStat || "None");
    const grid = document.getElementById('stats-grid');
    if (!grid) return;

    grid.querySelectorAll('.stat-card').forEach(card => {
        const primary = card.dataset.stat || "";
        const alt = card.dataset.statAlt || "";
        const isActive = (val !== "None") && (val === primary || (alt && val === alt));
        card.classList.toggle('stat-active', isActive);

        const badge = card.querySelector('.stat-active-badge');
        if (badge) {
            if (alt && val === primary) badge.textContent = "KEY · TEMP";
            else if (alt && val === alt) badge.textContent = "KEY · LOAD";
            else badge.textContent = "ON KEY";
        }
        card.querySelectorAll('[data-pick-stat]').forEach(seg => {
            seg.classList.toggle('seg-active', isActive && seg.dataset.pickStat === val);
        });
    });
}

/**
 * Save the user's choice of what should display on the physical button.
 */
function saveDisplayStat(val) {
    const sel = document.getElementById('display_stat');
    if (sel) sel.value = val;
    syncActiveStatCard(val);
    if (!websocket) return;
    
    // Maintain layout_order and custom icons to prevent wipes
    const grid = document.getElementById('stats-grid');
    const order = grid ? [...grid.querySelectorAll('.stat-card')].map(card => card.id) : [];

    const liveId = SettingsManager?.lastSettings?.identifier || lastSettings?.identifier;
    const domId = (document.getElementById('action-id-display')?.innerText || "").trim();
    const slotId = (liveId && liveId !== "--") ? liveId : ((domId && domId !== "--") ? domId : "");
    const newSettings = { 
        ...(lastSettings || {}),
        ...(typeof SettingsManager !== 'undefined' ? (SettingsManager.lastSettings || {}) : {}),
        display_stat: val, 
        identifier: slotId,
        instance_id: SettingsManager?.lastSettings?.instance_id || lastSettings?.instance_id || "",
        layout_order: order
    };

    if (typeof SettingsManager !== 'undefined') {
        SettingsManager.logToPlugin(`${slotId || "STA"} Display Stat changed -> '${val}'`, "SETTINGS");
    }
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
    const liveId = SettingsManager?.lastSettings?.identifier || lastSettings?.identifier;
    const domId = (document.getElementById('action-id-display')?.innerText || "").trim();
    const slotId = (liveId && liveId !== "--") ? liveId : ((domId && domId !== "--") ? domId : "");

    const newSettings = {
        ...(lastSettings || {}),
        ...(typeof SettingsManager !== 'undefined' ? (SettingsManager.lastSettings || {}) : {}),
        display_stat: document.getElementById('display_stat').value,
        identifier: slotId,
        instance_id: SettingsManager?.lastSettings?.instance_id || lastSettings?.instance_id || "",
        layout_order: order
    };

    if (typeof SettingsManager !== 'undefined') {
        SettingsManager.logToPlugin(`${slotId || "STA"} Saved telemetry card layout order (${order.length} cards)`, "SETTINGS");
    }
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
