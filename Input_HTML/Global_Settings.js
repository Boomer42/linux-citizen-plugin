/**
 * Global_Settings.js
 * 
 * Container logic for the multi-tab settings system.
 */

let cachedSettings = {};
let cachedInstanceId = "";
let cachedLogs = "";

/**
 * Initialize Tab Listeners
 */
function initTabs() {
    console.log("Global Settings: Initializing Tab Listeners...");
    const buttons = document.querySelectorAll('.tab-btn');
    
    buttons.forEach(btn => {
        btn.addEventListener('click', () => {
            const targetUrl = btn.getAttribute('data-tab');
            console.log("Global Settings: Switching to tab:", targetUrl);
            
            // UI Update
            buttons.forEach(b => b.classList.remove('active'));
            btn.classList.add('active');

            // Load Iframe
            const iframe = document.getElementById('tab-iframe');
            iframe.src = targetUrl;

            // Sync data to the new tab once it's ready
            iframe.onload = () => {
                console.log("Global Settings: Tab loaded, syncing data...");
                syncCurrentDataToTab();
            };
        });
    });
}

/**
 * Sync logic
 */
function syncCurrentDataToTab() {
    const iframe = document.getElementById('tab-iframe');
    if (!iframe || !iframe.contentWindow) return;

    // Send data to the active tab iframe
    iframe.contentWindow.postMessage({
        type: 'updateLocalUI',
        settings: cachedSettings,
        instanceId: cachedInstanceId
    }, '*');

    iframe.contentWindow.postMessage({
        type: 'updateGlobalUI',
        settings: cachedSettings
    }, '*');

    if (iframe.src.includes('DebugLog.html')) {
        iframe.contentWindow.postMessage({ type: 'updateLogs', logs: cachedLogs }, '*');
    }
}

/**
 * Parent Communication
 */
window.addEventListener('message', (event) => {
    const data = event.data;
    console.log("Global Settings: Received message from parent/tab:", data.type);

    if (data.type === 'syncSettings') {
        cachedSettings = data.settings || {};
        cachedInstanceId = data.instanceId || "";
        syncCurrentDataToTab();
    }

    if (data.type === 'syncLogs') {
        cachedLogs = data.logs || "";
        syncCurrentDataToTab();
    }

    if (data.type === 'globalSettingChanged') {
        cachedSettings[data.key] = data.value;
    }
});

// Save logic
document.getElementById('saveGlobalsButton').onclick = () => {
    window.parent.postMessage({
        type: 'saveSettingsTrigger',
        settings: cachedSettings
    }, '*');

    const btn = document.getElementById('saveGlobalsButton');
    const originalText = btn.innerText;
    btn.style.background = "#ffffff";
    btn.style.color = "#228b22";
    btn.innerText = "Settings Saved!";
    setTimeout(() => {
        btn.style.background = "";
        btn.style.color = "";
        btn.innerText = originalText;
    }, 1500);
};

// Start
initTabs();
// Notify parent we are ready
window.parent.postMessage({ type: 'settingsReady' }, '*');
