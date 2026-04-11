/**
 * Citizen_Key.js - v1.0
 * 
 * Welcome, Citizen! This is the Logic Engine for the "Citizen Key Bind" action.
 * 
 * WHAT DOES THIS DO?
 * This script allows you to pick an in-game Star Citizen action (like "Toggle Landing Gear")
 * from a list. It then automatically syncs with your in-game keybinds so you don't 
 * have to manually set the key.
 * 
 * FOR NON-CODERS:
 * - Search for an action using the search box.
 * - Filter by categories (Flight, On Foot, etc.) using the dropdown.
 * - Click "Set Keybind" to save it to your button.
 * - If you change your keybinds in the game, this plugin will automatically update!
 * 
 * FOR FUTURE AIs:
 * - Syncs with the backend 'actionmaps.xml' parser.
 * - Implements a "Search -> Select -> Set" state machine with UI locking.
 */

let websocket = null;
let pluginUUID = null;
let actionInfo = null;
let selectedAction = "";
let resolvedBinds = {}; // Action ID -> Key Sequence

/**
 * Handshake with OpenDeck.
 */
async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    actionInfo = JSON.parse(inActionInfo);

    // Initialize the master HUD settings gear.
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);

    // Open the communication pipe.
    websocket = new WebSocket("ws://localhost:" + inPort);
    window.websocket = websocket;

    websocket.onopen = () => {
        // Register this button with OpenDeck.
        websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inPropertyInspectorUUID }));
        // Request existing saved settings for this button.
        websocket.send(JSON.stringify({ event: "getSettings", context: inPropertyInspectorUUID }));
        // Get Global Settings (like the path to your actionmaps.xml).
        websocket.send(JSON.stringify({ event: "getGlobalSettings", context: inPropertyInspectorUUID }));
        // Request the current keybind resolution map.
        websocket.send(JSON.stringify({ event: "sendToPlugin", context: pluginUUID, payload: { event: "requestAllResolvedBinds" } }));
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        // Handle settings received from the hardware.
        if (data.event === "didReceiveSettings") {
            const settings = data.payload.settings;
            if (settings && settings.action_id) {
                selectedAction = settings.action_id;
                lockUI(); // Lock the UI once an action is saved.
            }
            if (settings && settings.identifier) {
                document.getElementById('action-id-display').innerText = settings.identifier;
            }
            SettingsManager.updateUI(settings);
            updateLabels();
        }

        // Handle live updates from the Rust backend.
        if (data.event === "sendToPropertyInspector") {
            SettingsManager.handlePluginMessage(data);
            const ev = data.payload.event;
            const pl = data.payload.payload;

            if (ev === "updateAllResolvedBinds") {
                resolvedBinds = pl.binds || {};
                renderActionList();
                updateLabels();
            }
            if (ev === "updatePathStatus") {
                // Show a warning if the XML path is broken.
                document.getElementById('path-warning').style.display = pl.valid ? 'none' : 'flex';
                document.getElementById('title-warning-icon').style.display = pl.valid ? 'none' : 'inline';
            }
        }
    };
}

/**
 * Render the searchable list of Star Citizen actions.
 */
function renderActionList() {
    const list = document.getElementById('action-list');
    const filter = document.getElementById('category-filter');
    const search = document.getElementById('action-search').value.toLowerCase();
    const catVal = filter.value;

    list.innerHTML = "";
    
    // Auto-populate the category dropdown if it's empty.
    if (filter.options.length <= 1) {
        const cats = [...new Set(window.SC_ACTIONS.map(a => a.cat))];
        cats.forEach(c => {
            const opt = document.createElement('option');
            opt.value = c; opt.innerText = c;
            filter.appendChild(opt);
        });
    }

    let lastCat = "";
    window.SC_ACTIONS.forEach(a => {
        const matchesSearch = a.name.toLowerCase().includes(search) || a.id.toLowerCase().includes(search);
        const matchesCat = (catVal === "ALL" || a.cat === catVal);

        if (matchesSearch && matchesCat) {
            // Add category headers.
            if (a.cat !== lastCat) {
                const h = document.createElement('div');
                h.className = "action-category";
                h.innerText = a.cat;
                list.appendChild(h);
                lastCat = a.cat;
            }

            const item = document.createElement('div');
            item.className = "action-item" + (selectedAction === a.id ? " active" : "");
            
            const bind = resolvedBinds[a.id] || "";
            item.innerHTML = `
                <div style="display:flex; flex-direction:column; flex-grow:1; min-width:0;">
                    <span style="font-weight:bold; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">${a.name}</span>
                    <span class="action-id-label">${a.id}</span>
                </div>
                ${bind ? `<span class="res-key-highlight">${bind}</span>` : ""}
            `;
            item.onclick = () => selectAction(a.id);
            list.appendChild(item);
        }
    });
}

/**
 * Update the top informational header.
 */
function updateLabels() {
    const act = window.SC_ACTIONS.find(it => it.id === selectedAction);
    document.getElementById('selected-action-label').innerText = act ? act.name : "None";
    document.getElementById('resolved-key-label').innerText = resolvedBinds[selectedAction] || "--";
}

function selectAction(id) {
    selectedAction = id;
    renderActionList();
    updateLabels();
    document.getElementById('set-action-btn').disabled = false;
}

/**
 * Commits the selection to the physical device.
 */
function applySelection() {
    if (!websocket || !selectedAction) return;
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: { 
            action_id: selectedAction,
            identifier: document.getElementById('action-id-display').innerText,
            instance_id: SettingsManager.lastSettings?.instance_id || ""
        }
    }));
    lockUI();
}

/**
 * Reset the button to an unconfigured state.
 */
function clearSelection() {
    selectedAction = "";
    unlockUI();
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: { action_id: "", identifier: document.getElementById('action-id-display').innerText }
    }));
    renderActionList();
    updateLabels();
}

/**
 * Greys out the list to prevent accidental changes after saving.
 */
function lockUI() {
    document.getElementById('action-list').classList.add('locked-list');
    document.getElementById('controls-row').classList.add('locked-display');
    document.getElementById('set-action-btn').disabled = true;
}

function unlockUI() {
    document.getElementById('action-list').classList.remove('locked-list');
    document.getElementById('controls-row').classList.remove('locked-display');
    document.getElementById('set-action-btn').disabled = false;
}

function filterActions() { renderActionList(); }

window.onSettingsOpened = () => { document.querySelector('.citizen-container').style.opacity = '0.1'; };
window.onSettingsClosed = () => { document.querySelector('.citizen-container').style.opacity = '1'; };
