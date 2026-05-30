/**
 * Citizen_Key.js - v1.0
 * 
 * This is the Logic Engine for the "Standard Star Citizen Keybind" action.
 * 
 * WHAT DOES THIS DO?
 * It lets you search and select from a list of standard Star Citizen actions 
 * (like "Flight Ready" or "Eject") and automatically triggers the correct key.
 * 
 * FOR NON-CODERS:
 * - Use the search bar to find an action.
 * - Click an action to select it.
 * - Click "Set Keybind" to save it to your deck.
 * - The plugin automatically knows the key because it reads your game files!
 * 
 * FOR FUTURE AIs:
 * - Synchronizes with the backend's "Resolved Binds" map.
 * - Manages selection state and UI locking for reliability.
 * - Forwards global settings and activity logs via the SettingsManager.
 */

let websocket = null;
let pluginUUID = null;
let actionInfo = null;
let selectedAction = ""; // The currently clicked ID.
let savedAction = "";    // The ID currently saved in the deck.
let resolvedBinds = {};

function populateCategories() {
    const dropdown = document.getElementById('category-filter');
    if (!dropdown || !window.SC_ACTIONS) return;
    // Don't duplicate options if already populated
    if (dropdown.options.length > 1) return;
    
    const cats = [...new Set(window.SC_ACTIONS.map(a => a.cat))];
    cats.forEach(cat => {
        const opt = document.createElement('option');
        opt.value = cat;
        opt.innerText = cat;
        dropdown.appendChild(opt);
    });
}

/**
 * Handshake with OpenDeck.
 */
async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    actionInfo = JSON.parse(inActionInfo);

    populateCategories();

    // Initialize the master HUD settings gear.
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);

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
        // Request the current keybind resolution map.
        SettingsManager.sendMessageToPlugin("requestAllResolvedBinds");
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);
        
        // Handle settings received from the hardware.
        if (data.event === "didReceiveSettings") {
            SettingsManager.logToPlugin("Received settings: " + JSON.stringify(data.payload), "CitizenKey");
            const settings = data.payload.settings || data.payload;
            if (settings && settings.action_id) {
                savedAction = settings.action_id;
                selectedAction = settings.action_id;
                lockUI();
            } else {
                savedAction = "";
                selectedAction = "";
                unlockUI(); // Ensure it is not greyed out
            }
            // Update the display labels immediately
            updateUIHeaders();
            SettingsManager.updateUI(settings);
            renderList();
        }

        // Handle events coming from the Rust backend.
        SettingsManager.logToPlugin("Received Event: " + data.event, "CitizenKey");
        if (data.event === "sendToPropertyInspector") {
            const ev = data.payload.event;
            const pl = data.payload.payload;
            
            SettingsManager.logToPlugin("Citizen_Key received event: " + ev);

            if (ev === "updateAllResolvedBinds") {
                resolvedBinds = pl.binds || {};
                renderList();
            }
            
            // Forward everything else to the master SettingsManager.
            SettingsManager.handlePluginMessage(data);
        }
    };
}

/**
 * Render the searchable list of Star Citizen actions.
 */
function renderList() {
    const list = document.getElementById('action-list');
    const searchInput = document.getElementById('action-search');
    const search = searchInput ? searchInput.value.toLowerCase() : "";
    const catFilter = document.getElementById('category-filter');
    const category = catFilter ? catFilter.value : "ALL";
    
    list.innerHTML = "";

    // Filter and sort the actions from our shared data file.
    const filtered = window.SC_ACTIONS.filter(a => {
        const matchesSearch = a.name.toLowerCase().includes(search) || a.id.toLowerCase().includes(search);
        const matchesCat = category === "ALL" || a.cat === category;
        return matchesSearch && matchesCat;
    });

    if (filtered.length === 0) {
        list.innerHTML = '<div style="text-align:center; padding: 20px; opacity:0.5;">No actions found.</div>';
        return;
    }

    let lastCat = "";

    filtered.forEach(action => {
        if (action.cat !== lastCat && category === "ALL") {
            const header = document.createElement('div');
            header.className = 'category-header';
            header.innerText = action.cat;
            list.appendChild(header);
            lastCat = action.cat;
        }

        const div = document.createElement('div');
        div.className = `action-item ${selectedAction === action.id ? 'active' : ''}`;
        
        const key = resolvedBinds[action.id] || "NONE";
        
        div.innerHTML = `
            <div style="display:flex; flex-direction:column; gap:2px;">
                <span style="font-weight:bold;">${action.name}</span>
                <span style="font-size:8px; opacity:0.6;">${action.id}</span>
            </div>
            <div class="res-key-display ${key !== "NONE" ? 'res-key-highlight' : 'res-key-none'}">${key.replace(/^n(?=\d)/, '')}</div>
        `;
        
        div.onclick = () => selectAction(action.id);
        list.appendChild(div);
    });
}

function updateUIHeaders() {
    document.getElementById('action-id-display').innerText = SettingsManager.lastSettings?.identifier || "--";
    document.getElementById('selected-action-label').innerText = savedAction || "None";
    document.getElementById('resolved-key-label').innerText = resolvedBinds[savedAction] || "--";
}

function selectAction(id) {
    selectedAction = id;
    renderList();
    updateUIHeaders();
    const btn = document.getElementById('set-action-btn');
    if (btn) btn.disabled = false;
}

/**
 * Save the selected action to the physical Stream Deck.
 */
function applySelection() {
    SettingsManager.logToPlugin("Attempting to save: " + selectedAction, "CitizenKey");
    if (!selectedAction || !websocket) {
        SettingsManager.logToPlugin("Save failed: No action selected or no websocket.", "CitizenKey");
        return;
    }
    
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: { 
            action_id: selectedAction,
            instance_id: SettingsManager.lastSettings?.instance_id || "",
            identifier: SettingsManager.lastSettings?.identifier || ""
        }
    }));
    SettingsManager.logToPlugin("Settings payload sent to websocket: " + selectedAction, "CitizenKey");

    savedAction = selectedAction;
    SettingsManager.logToPlugin("Updating UI Headers for Action: " + savedAction, "CitizenKey");
    updateUIHeaders();
    lockUI();
    SettingsManager.updateUI({ 
        action_id: selectedAction,
        instance_id: SettingsManager.lastSettings?.instance_id || "",
        identifier: SettingsManager.lastSettings?.identifier || ""
    });
}

/**
 * Reset the button.
 */
function clearSelection() {
    SettingsManager.logToPlugin("Clearing selection...", "CitizenKey");
    selectedAction = "";
    savedAction = "";
    unlockUI();
    websocket.send(JSON.stringify({
        event: "setSettings",
        context: pluginUUID,
        payload: { action_id: "", identifier: SettingsManager.lastSettings?.identifier || "" }
    }));
    SettingsManager.logToPlugin("Settings cleared, updating UI Headers.", "CitizenKey");
    updateUIHeaders();
    renderList();
    SettingsManager.updateUI({ 
        action_id: "",
        instance_id: SettingsManager.lastSettings?.instance_id || "",
        identifier: SettingsManager.lastSettings?.identifier || ""
    });
}

function lockUI() {
    const listContainer = document.getElementById('action-list');
    if (listContainer) listContainer.classList.add('locked-list');
    const btn = document.getElementById('set-action-btn');
    if (btn) btn.disabled = true;
}

function unlockUI() {
    const listContainer = document.getElementById('action-list');
    if (listContainer) listContainer.classList.remove('locked-list');
    const btn = document.getElementById('set-action-btn');
    if (btn) btn.disabled = false;
}

// Fade background when settings overlay is open.
window.onSettingsOpened = () => { document.getElementById('main-view').style.opacity = '0.1'; };
window.onSettingsClosed = () => { document.getElementById('main-view').style.opacity = '1'; };
