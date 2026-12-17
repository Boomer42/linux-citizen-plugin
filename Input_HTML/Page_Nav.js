/**
 * Page_Nav.js — Universal In-Plugin Virtual Pages & Visual Deck Map UI (`PGN-##`)
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * Controls multi-page Star Citizen layouts, visual Deck Map drag-and-drop, and built-in
 * Star Citizen Starter presets right inside Linux Citizen:
 *   - 4 clean modes:
 *       1. Home        — jump back to Home Page 1 AND set how many Home pages you want (1–20).
 *       2. Next / Prev — flip forward or backward (choose Previous or Next right in settings).
 *       3. Category    — create any Suggested or Custom category with 1–20 pages (`− 1 +`).
 *       4. Action      — plug any real Linux Citizen action onto THIS spot on the current page.
 *   - Visual Deck Map (`Map` button): inspect every page, 60fps FLIP drag-swap keys & dials,
 *     copy across pages, pin/clear remotely, backup/restore JSON, or load Starter presets.
 *
 * FOR FUTURE AIs:
 * - Supports standalone PageNav (`Page_Nav.html`), hosted sub-actions (`?hosted=1`), and morphed
 *   standalone actions (`?override=1`) without duplicating action code.
 * - Never mutates `linux_citizen_pages.json` directly; all edits go through Rust `common_events()`.
 */

let websocket = null;
let pluginUUID = null;
let lastSettings = {};
let saveDebounceTimer = null;

// True when Page_Nav.html is embedded inside a blanked/morphed click-and-dragged standalone action
// (`Page_Nav.html?override=1`) so edits persist cleanly via `setVirtualSlotOverride`!
const _pgnParams = new URLSearchParams(window.location.search);
const _pgnIsOverride = _pgnParams.get('override') === '1' && window.parent && window.parent !== window;

let activePage = "home";
let activePageDisplay = "Home";
let homePagesCount = 1;
let sectionsMap = {};
let allPages = [{ id: "home", label: "Home Page", section: "__home__", page: 1, total: 1 }];
let yieldedPinnedArrow = "";
let lastGlobalSettings = {};

// Zero-Duplication Real Action Host state (mounts the real HTML PI inside `#hosted-action-frame`)
const HOSTED_ACTION_META = {
    citizen:    { file: "Citizen_Key.html",  label: "Citizen Keybind",     uuid: "com.linuxcitizen.starcitizen.CitizenKey" },
    custom:     { file: "Custom_Key.html",   label: "Custom Keybind",      uuid: "com.linuxcitizen.starcitizen.CustomKey" },
    group:      { file: "Custom_Group.html", label: "Custom Group Bind",   uuid: "com.linuxcitizen.starcitizen.CustomGroupBind" },
    stats:      { file: "Statistics.html",   label: "Live Statistics",     uuid: "com.linuxcitizen.starcitizen.Statistics" },
    start_game: { file: "Start_Game.html",   label: "Start Star Citizen",  uuid: "com.linuxcitizen.starcitizen.StartGame" },
    task_kill:  { file: "Task_Kill.html",    label: "End Star Citizen",    uuid: "com.linuxcitizen.starcitizen.TaskKill" }
};
let mountedHostedAction = "";
let hostedFrameReady = false;
let choosingActionOverlay = false;

// Visual Virtual Deck Map state (toggled from the `.page-bar` "Map" button)
let deckMapOpen = false;
let deckMapData = null;
let deckMapPreviewPage = "";
let deckMapSelectedId = "";
let deckMapDragSlot = "";
let deckBackupDeviceId = "deck";

const DECK_MAP_DEFAULT_ICONS = {
    "default:citizen":    "../Default_Icons/OLED_CitizenKey_Default.png",
    "default:custom":     "../Default_Icons/OLED_CustomKey_Default.png",
    "default:group":      "../Default_Icons/OLED_GroupBind_Default.png",
    "default:stats":      "../Default_Icons/Penguin_Statistics.png",
    "default:start_game": "../Default_Icons/OLED_Start_Default.png",
    "default:task_kill":  "../Default_Icons/OLED_End_Default.png",
    "default:volume":     "../Default_Icons/OLED_VolumeDial_Default.png",
    "default:dial":       "../Default_Icons/OLED_CustomDial_Default.png",
    "default:page_nav":   "../Default_Icons/OLED_PageNav_Default.png"
};

function getKnownSectionPageCount(secName) {
    const clean = (secName && secName.trim()) ? secName.trim().toLowerCase() : "custom";
    for (const [k, v] of Object.entries(sectionsMap || {})) {
        if (k.trim().toLowerCase() === clean) {
            const n = parseInt(v, 10);
            if (Number.isFinite(n) && n >= 1) return Math.min(20, n);
        }
    }
    return null;
}

const SUGGESTED_CATEGORIES = [
    { name: "Flying",      display: "Flying / Flight",      label: "FLYING",      icon: "flight_move" },
    { name: "On Foot",     display: "On Foot / FPS",        label: "ON FOOT",     icon: "on_foot" },
    { name: "Combat",      display: "Combat / Weapons",     label: "COMBAT",      icon: "weapon" },
    { name: "Emotes",      display: "Emotes & Social",      label: "EMOTES",      icon: "emote" },
    { name: "Mining",      display: "Mining",               label: "MINING",      icon: "mining" },
    { name: "Salvage",     display: "Salvage & Tractor",    label: "SALVAGE",     icon: "salvage" },
    { name: "Ground",      display: "Ground Vehicles",      label: "GROUND",      icon: "ground_vehicle" },
    { name: "Turret",      display: "Turret / Gunner",      label: "TURRET",      icon: "turret" },
    { name: "Engineering", display: "Engineering / Power",  label: "ENGINEERING", icon: "power_bolt" },
    { name: "Camera",      display: "Camera & Media",       label: "CAMERA",      icon: "camera" },
    { name: "Medical",     display: "Medical / Rescue",     label: "MEDICAL",     icon: "medpen" },
    { name: "Custom",      display: "Custom Section...",    label: "CUSTOM",      icon: "tools" }
];

// 40 crisp Star Citizen Style 5 OLED vector glyphs (5 rows x 8 — Page Navigator penguin removed!)
const ICON_GALLERY = [
    // Flight & Ship
    { key: "flight_move",    title: "Flight / Ship" },
    { key: "quantum",        title: "Quantum Drive / Warp" },
    { key: "landing_gear",   title: "Landing Gear" },
    { key: "dock",           title: "Docking" },
    { key: "vtol",           title: "VTOL Thrusters" },
    { key: "engine",         title: "Engines" },
    { key: "power",          title: "Power" },
    { key: "exit_seat",      title: "Exit Seat" },
    // Combat & Defense
    { key: "weapon",         title: "Combat / Weapons" },
    { key: "missile",        title: "Missiles / Ordnance" },
    { key: "target",         title: "Targeting" },
    { key: "shield",         title: "Shields" },
    { key: "countermeasure", title: "Countermeasures / Flares" },
    { key: "radar_ping",     title: "Radar / Ping" },
    { key: "turret",         title: "Turret / Gunner" },
    { key: "eject",          title: "Eject / Hazard" },
    // FPS, Medical & Industrial
    { key: "on_foot",        title: "On Foot / FPS" },
    { key: "eva",            title: "EVA / Zero-G" },
    { key: "medpen",         title: "Medical / MedPen" },
    { key: "grenade",        title: "Tactical / Grenade" },
    { key: "mining",         title: "Mining" },
    { key: "salvage",        title: "Salvage" },
    { key: "tractor",        title: "Tractor Beam / Cargo" },
    { key: "ground_vehicle", title: "Ground Vehicles" },
    // Systems, Comms & Media
    { key: "mobiglas",       title: "mobiGlas" },
    { key: "mfd",            title: "MFDs / Displays" },
    { key: "door",           title: "Ship Doors / Locks" },
    { key: "light",          title: "Lights / Headlights" },
    { key: "hail",           title: "Comms / ATC Hail" },
    { key: "mic_voip",       title: "VOIP / Voice" },
    { key: "emote",          title: "Emotes & Social" },
    { key: "camera",         title: "Camera & Media" },
    // Navigation, Utility & Favorites
    { key: "home",           title: "Home" },
    { key: "star",           title: "Favorites" },
    { key: "power_bolt",     title: "Engineering / Energy" },
    { key: "tools",          title: "Tools / Custom" },
    { key: "invite",         title: "Party / Social" },
    { key: "stopwatch",      title: "Timer / Speed" },
    { key: "speed_limiter",  title: "Speed Limiter" },
    { key: "hud",            title: "HUD / Visor" }
];

const cachedGlyphPreviews = {};

function getPureGlyphPreviewUri(iconKey, withBar = true) {
    const key = (!iconKey || iconKey === "penguin_book") ? "tools" : iconKey;
    const cacheKey = `${key}|${withBar ? 1 : 0}`;
    if (cachedGlyphPreviews[cacheKey]) return cachedGlyphPreviews[cacheKey];
    if (window.SCIconGenerator && typeof window.SCIconGenerator.renderGlyphOnlyIcon === "function") {
        const uri = window.SCIconGenerator.renderGlyphOnlyIcon(key, withBar);
        cachedGlyphPreviews[cacheKey] = uri;
        return uri;
    }
    return "../Default_Icons/OLED_PageNav_Default.png";
}

function getPureArrowSvg(dir) {
    if (dir === "both") {
        return `<svg viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">`
            + `<rect width="100" height="100" fill="#000000"/>`
            + `<path d="M22 36 H76 M61 23 L77 36 L61 49" fill="none" stroke="#00f0ff" stroke-width="8.5" stroke-linecap="round" stroke-linejoin="round"/>`
            + `<path d="M78 66 H24 M39 53 L23 66 L39 79" fill="none" stroke="#ffffff" stroke-width="8.5" stroke-linecap="round" stroke-linejoin="round"/>`
            + `<rect x="20" y="90" width="60" height="5" rx="2.5" fill="#00f0ff"/>`
            + `</svg>`;
    }
    const path = dir === "next"
        ? "M20 50 H78 M58 30 L80 50 L58 70"
        : "M80 50 H22 M42 30 L20 50 L42 70";
    return `<svg viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">`
        + `<rect width="100" height="100" fill="#000000"/>`
        + `<path d="${path}" fill="none" stroke="#00f0ff" stroke-width="10" stroke-linecap="round" stroke-linejoin="round"/>`
        + `<rect x="20" y="88" width="60" height="6" rx="3" fill="#00f0ff"/>`
        + `</svg>`;
}

function populateModeButtonIcons() {
    const homeEl = document.getElementById('mthumb-home');
    if (homeEl) homeEl.innerHTML = `<img src="${getPureGlyphPreviewUri('home', true)}" alt="Home">`;

    const stepEl = document.getElementById('mthumb-step');
    if (stepEl) stepEl.innerHTML = getPureArrowSvg('both');

    const catEl = document.getElementById('mthumb-category');
    if (catEl) catEl.innerHTML = `<img src="${getPureGlyphPreviewUri('tools', true)}" alt="Category">`;

    const actEl = document.getElementById('mthumb-action');
    if (actEl) actEl.innerHTML = `<img src="${getPureGlyphPreviewUri('power_bolt', true)}" alt="Action">`;

    const prevEl = document.getElementById('dthumb-prev');
    if (prevEl) prevEl.innerHTML = getPureArrowSvg('prev');

    const nextEl = document.getElementById('dthumb-next');
    if (nextEl) nextEl.innerHTML = getPureArrowSvg('next');
}

function getLiveSettings() {
    const sm = SettingsManager.lastSettings || {};
    const base = { ...sm, ...(lastSettings || {}) };
    const rawCount = parseInt(base.page_count, 10);
    return {
        identifier: base.identifier || "",
        instance_id: base.instance_id || "",
        nav_mode: base.nav_mode !== undefined ? base.nav_mode : "category",
        hosted_action: base.hosted_action || "",
        hosted_settings: (base.hosted_settings && typeof base.hosted_settings === "object") ? base.hosted_settings : null,
        section_name: base.section_name || "",
        home_profile: base.home_profile || "Default",
        page_count: Number.isFinite(rawCount) && rawCount >= 1 ? Math.min(20, rawCount) : 1,
        label: base.label || "",
        icon_key: base.icon_key || "flight_move",
        wrap_around: !!base.wrap_around,
        back_to_home_on_first: !!base.back_to_home_on_first,
        go_home_on_last: !!base.go_home_on_last,
        action_id: "",
        custom_key: base.custom_key || "",
        hold_mode: base.hold_mode || "tap",
        hold_duration_ms: parseInt(base.hold_duration_ms, 10) || 1500,
        img_default: sm.img_default !== undefined ? sm.img_default : (base.img_default || ""),
        img_pressed: sm.img_pressed !== undefined ? sm.img_pressed : (base.img_pressed || ""),
        img_toggle: sm.img_toggle !== undefined ? sm.img_toggle : (base.img_toggle || ""),
        auto_default_icon: sm.auto_default_icon !== undefined ? !!sm.auto_default_icon : !!base.auto_default_icon,
        auto_pressed_icon: sm.auto_pressed_icon !== undefined ? !!sm.auto_pressed_icon : !!base.auto_pressed_icon,
        default_icons_initialized: !!base.default_icons_initialized,
        pinned_to_slot: sm.pinned_to_slot !== undefined ? !!sm.pinned_to_slot : !!base.pinned_to_slot
    };
}

async function connectElgatoStreamDeckSocket(inPort, inPropertyInspectorUUID, inRegisterEvent, inInfo, inActionInfo) {
    pluginUUID = inPropertyInspectorUUID;
    await SettingsManager.init('settings-container', 'gear-toggle', inPropertyInspectorUUID);
    populateModeButtonIcons();
    buildIconGallery();
    renderCategoryTrigger();

    websocket = new WebSocket("ws://localhost:" + inPort);
    window.websocket = websocket;

    websocket.onopen = () => {
        websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inPropertyInspectorUUID }));
        websocket.send(JSON.stringify({ event: "getSettings", context: inPropertyInspectorUUID }));
        websocket.send(JSON.stringify({ event: "getGlobalSettings", context: inPropertyInspectorUUID }));
        SettingsManager.sendMessageToPlugin("requestVirtualPageState");
    };

    websocket.onmessage = (event) => {
        const data = JSON.parse(event.data);

        if (data.event === "didReceiveGlobalSettings") {
            lastGlobalSettings = data.payload?.settings || {};
            SettingsManager.globalSettings = lastGlobalSettings;
            postToHostedChild(data);
        }

        if (data.event === "didReceiveSettings") {
            const s = data.payload.settings || {};
            if (_pgnIsOverride) {
                // In override mode, the parent standalone action's OpenDeck settings belong to its
                // native page (e.g. Home) — never overwrite our virtual PageNav state with them!
                if (s.instance_id && !lastSettings.instance_id) {
                    lastSettings.instance_id = s.instance_id;
                }
                return;
            }
            lastSettings = s;
            if (s.identifier) {
                const el = document.getElementById('action-id-display');
                if (el) el.innerText = s.identifier;
                const badge = document.getElementById('studio-id-badge');
                if (badge) badge.textContent = s.identifier;
            }
            SettingsManager.updateUI(s);
            syncUI();
            if (s.nav_mode === 'hosted' && !choosingActionOverlay) {
                pushSettingsToHostedChild();
            }
        }

        if (data.event === "sendToPropertyInspector") {
            SettingsManager.handlePluginMessage(data);
            const ev = data.payload?.event;
            const pl = data.payload?.payload;

            if (ev === undefined && data.payload && data.payload.instance_id !== undefined) {
                if (_pgnIsOverride) return;
                lastSettings = data.payload;
                if (lastSettings.identifier) {
                    const el = document.getElementById('action-id-display');
                    if (el) el.innerText = lastSettings.identifier;
                    const badge = document.getElementById('studio-id-badge');
                    if (badge) badge.textContent = lastSettings.identifier;
                }
                SettingsManager.updateUI(lastSettings);
                syncUI();
                if (lastSettings.nav_mode === 'hosted' && !choosingActionOverlay) {
                    pushSettingsToHostedChild();
                }
                return;
            }

            // Forward live plugin responses (resolved binds, image picker results, live stats,
            // game status, permissions/dependencies/logs) straight into the mounted real action PI!
            postToHostedChild(data);

            if (ev === "updateActiveVirtualPage" && pl) {
                const pageChanged = (pl.active_page || "home") !== activePage;
                if (pageChanged) choosingActionOverlay = false;
                activePage = pl.active_page || "home";
                activePageDisplay = pl.active_page_display || "Home";
                homePagesCount = Math.max(1, Math.min(20, parseInt(pl.home_pages, 10) || 1));
                sectionsMap = (pl.sections && typeof pl.sections === "object") ? pl.sections : {};
                yieldedPinnedArrow = pl.yielded_pinned_arrow || "";
                allPages = Array.isArray(pl.pages) && pl.pages.length > 0
                    ? pl.pages
                    : [{ id: "home", label: "Home Page", section: "__home__", page: 1, total: 1 }];
                const slotBadge = document.getElementById('slot-label-badge');
                if (slotBadge && pl.slot_label) slotBadge.textContent = pl.slot_label;
                populatePageDropdown();

                // In override mode (morphed standalone dragged button), hydrate PageNav state
                // directly from `pl.virtual_override` or clean blank chooser if `pl.is_blank_on_page`!
                if (_pgnIsOverride) {
                    if (pl.virtual_override && typeof pl.virtual_override === "object") {
                        lastSettings = { ...pl.virtual_override, __lc_virtual_nav: true };
                        const el = document.getElementById('action-id-display');
                        if (el) el.innerText = lastSettings.identifier || "--";
                        SettingsManager.updateUI(lastSettings);
                        syncUI();
                        if (lastSettings.nav_mode === 'hosted' && !choosingActionOverlay) {
                            pushSettingsToHostedChild();
                        }
                        return;
                    } else if (pl.is_blank_on_page) {
                        lastSettings = {
                            identifier: "",
                            instance_id: lastSettings.instance_id || "",
                            nav_mode: "",
                            hosted_action: "",
                            hosted_settings: null,
                            pinned_to_slot: false,
                            __lc_virtual_nav: true
                        };
                        const el = document.getElementById('action-id-display');
                        if (el) el.innerText = "--";
                        SettingsManager.updateUI(lastSettings);
                    }
                }
                syncUI();
                if (deckMapOpen) {
                    if (pageChanged) deckMapPreviewPage = activePage;
                    requestDeckMap(deckMapPreviewPage || activePage);
                }
            }

            if (ev === "deckMapSnapshot" && pl) {
                deckMapData = pl;
                deckMapPreviewPage = pl.preview_page || activePage || "home";
                if (deckMapOpen) renderDeckMap();
            }

            if (ev === "deckMapResult" && pl) {
                showToast(pl.message || (pl.ok ? "Deck updated" : "Deck update failed"), !pl.ok);
            }

            if (ev === "virtualLayoutExported" && pl) {
                deckBackupDeviceId = pl.device_id || "deck";
                const ta = document.getElementById('dm-backup-text');
                if (ta) {
                    ta.value = pl.json || "";
                    ta.scrollTop = 0;
                }
                const cBtn = document.getElementById('dm-btn-copy-json');
                const dBtn = document.getElementById('dm-btn-dl-json');
                if (cBtn) cBtn.disabled = false;
                if (dBtn) dBtn.disabled = false;
            }
        }
    };
}

function populatePageDropdown() {
    const sel = document.getElementById('active-page-select');
    if (!sel) return;
    sel.innerHTML = "";
    allPages.forEach(p => {
        const opt = document.createElement('option');
        opt.value = p.id;
        opt.textContent = p.label;
        sel.appendChild(opt);
    });
    if (!allPages.some(p => p.id === activePage)) {
        const opt = document.createElement('option');
        opt.value = activePage;
        opt.textContent = activePageDisplay;
        sel.appendChild(opt);
    }
    sel.value = activePage;

    // Show Delete Page / Category menu button whenever there is a multi-page Home OR any Category
    const delBtn = document.getElementById('btn-del-section');
    if (delBtn) {
        const hasCategories = Object.keys(sectionsMap || {}).length > 0;
        const canDeleteAnything = (homePagesCount > 1) || hasCategories;
        delBtn.style.display = canDeleteAnything ? "inline-flex" : "none";
        delBtn.title = "Delete this single page OR delete a whole category";
    }
    closeDeleteMenu();
}

function closeDeleteMenu() {
    document.getElementById('delete-page-menu')?.classList.remove('open');
}

function toggleDeleteMenu(e) {
    if (e) e.stopPropagation();
    const menu = document.getElementById('delete-page-menu');
    const btn = document.getElementById('btn-del-section');
    if (!menu || !btn) return;
    if (menu.classList.contains('open')) {
        closeDeleteMenu();
        return;
    }
    closeCategoryMenu();
    buildDeleteMenu(menu);

    const rect = btn.getBoundingClientRect();
    const width = 235;
    menu.style.width = width + 'px';
    menu.style.left = Math.max(6, Math.min(rect.right - width, window.innerWidth - width - 6)) + 'px';
    menu.classList.add('open');

    const menuH = Math.min(menu.scrollHeight, 220);
    if (rect.bottom + menuH + 6 <= window.innerHeight) {
        menu.style.top = (rect.bottom + 4) + 'px';
    } else {
        menu.style.top = Math.max(6, rect.top - menuH - 4) + 'px';
    }
}

function buildDeleteMenu(menu) {
    menu.innerHTML = "";
    const curObj = allPages.find(p => p.id === activePage);
    const isCatPage = !!(curObj && curObj.section && curObj.section !== "__home__");
    const isHomeMulti = !isCatPage && homePagesCount > 1;

    const addOption = (iconName, label, sub, onClick) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'del-menu-opt';
        const left = document.createElement('span');
        left.style.display = 'inline-flex';
        left.style.alignItems = 'center';
        left.style.gap = '6px';
        left.innerHTML = `${window.HUDIcons ? HUDIcons.svg(iconName, 12) : ''}<span></span>`;
        left.querySelector('span').textContent = label;
        b.appendChild(left);
        if (sub) {
            const right = document.createElement('span');
            right.className = 'del-menu-sub';
            right.textContent = sub;
            b.appendChild(right);
        }
        b.onclick = (ev) => {
            ev.stopPropagation();
            closeDeleteMenu();
            onClick();
        };
        menu.appendChild(b);
    };

    const addHeader = (text) => {
        const h = document.createElement('div');
        h.className = 'del-menu-hdr';
        h.textContent = text;
        menu.appendChild(h);
    };

    if (isCatPage) {
        addHeader(`Current: ${curObj.section}`);
        addOption(
            'page',
            `Delete This Page`,
            `Page ${curObj.page}/${curObj.total}`,
            () => deleteSinglePage(activePage, `${curObj.section} • Page ${curObj.page}`)
        );
        addOption(
            'category_del',
            `Delete Whole Category`,
            `All ${curObj.total}p`,
            () => deleteSectionByName(curObj.section)
        );
    } else if (isHomeMulti) {
        addHeader(`Current: Home`);
        const curHomePage = curObj?.page || 1;
        addOption(
            'page',
            `Delete This Home Page`,
            `Page ${curHomePage}/${homePagesCount}`,
            () => deleteSinglePage(activePage, `Home • Page ${curHomePage}`)
        );
    }

    const otherCats = Object.entries(sectionsMap || {})
        .filter(([name]) => !isCatPage || name.toLowerCase() !== curObj.section.toLowerCase())
        .sort((a, b) => a[0].localeCompare(b[0]));

    if (otherCats.length > 0) {
        if (isCatPage || isHomeMulti) {
            const sep = document.createElement('div');
            sep.className = 'del-menu-sep';
            menu.appendChild(sep);
        }
        addHeader(isCatPage ? 'Other Categories' : 'Delete Whole Category');
        otherCats.forEach(([secName, cnt]) => {
            const n = Math.max(1, parseInt(cnt, 10) || 1);
            addOption(
                'trash',
                secName,
                `${n} ${n === 1 ? 'page' : 'pages'}`,
                () => deleteSectionByName(secName)
            );
        });
    }
}

function deleteSinglePage(pageId, friendlyName) {
    SettingsManager.logToPlugin(`Page Nav: deleting single page '${pageId}'`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("deleteVirtualPage", { page_id: pageId });
    showToast(`Deleted ${friendlyName || pageId}`);
}

function deleteSectionByName(secName) {
    if (!secName) return;
    SettingsManager.logToPlugin(`Page Nav: deleting category '${secName}'`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("deleteVirtualSection", { section_name: secName });
    showToast(`Deleted category '${secName}'`);
}

function deleteActiveSection() {
    const curObj = allPages.find(p => p.id === activePage);
    if (!curObj || !curObj.section || curObj.section === "__home__") return;
    deleteSectionByName(curObj.section);
}

function renderCategoryTrigger() {
    const cur = getLiveSettings();
    const match = SUGGESTED_CATEGORIES.find(c => c.name === cur.section_name);
    const thumb = document.getElementById('suggested-cat-thumb');
    const lbl = document.getElementById('suggested-cat-label');
    if (thumb) {
        const iconKey = match ? match.icon : (cur.icon_key || "tools");
        thumb.innerHTML = `<img src="${getPureGlyphPreviewUri(iconKey, true)}" alt="Category Icon">`;
    }
    if (lbl) {
        lbl.textContent = match
            ? match.display
            : (cur.section_name ? `Custom: ${cur.section_name}` : "-- Choose Suggested Category --");
    }
}

function buildCategoryMenu() {
    const menu = document.getElementById('suggested-cat-menu');
    if (!menu) return;
    const cur = getLiveSettings();
    menu.innerHTML = "";
    SUGGESTED_CATEGORIES.forEach(cat => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'cat-opt' + (cur.section_name === cat.name ? ' selected' : '');
        const uri = getPureGlyphPreviewUri(cat.icon, true);
        btn.innerHTML = `<span class="opt-tile"><img src="${uri}" alt="${cat.display}"></span><span>${cat.display}</span>`;
        btn.onclick = (e) => {
            e.stopPropagation();
            closeCategoryMenu();
            onSuggestedCategoryPicked(cat.name);
        };
        menu.appendChild(btn);
    });
}

function toggleCategoryMenu(e) {
    if (e) e.stopPropagation();
    const menu = document.getElementById('suggested-cat-menu');
    const trig = document.getElementById('suggested-cat-trigger');
    if (!menu || !trig) return;
    if (menu.classList.contains('open')) {
        closeCategoryMenu();
        return;
    }
    buildCategoryMenu();
    const rect = trig.getBoundingClientRect();
    const width = Math.max(rect.width, 200);
    menu.style.width = width + 'px';
    menu.style.left = Math.max(6, Math.min(rect.left, window.innerWidth - width - 6)) + 'px';
    menu.classList.add('open');
    trig.classList.add('open');

    const menuH = Math.min(menu.scrollHeight, 220);
    if (rect.bottom + menuH + 6 <= window.innerHeight) {
        menu.style.top = (rect.bottom + 3) + 'px';
    } else {
        menu.style.top = Math.max(6, rect.top - menuH - 3) + 'px';
    }
}

function closeCategoryMenu() {
    document.getElementById('suggested-cat-menu')?.classList.remove('open');
    document.getElementById('suggested-cat-trigger')?.classList.remove('open');
}

document.addEventListener('mousedown', (e) => {
    if (!e.target.closest('#suggested-cat-menu') && !e.target.closest('#suggested-cat-trigger')) {
        closeCategoryMenu();
    }
    if (!e.target.closest('#delete-page-menu') && !e.target.closest('#btn-del-section')) {
        closeDeleteMenu();
    }
});
document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
        closeCategoryMenu();
        closeDeleteMenu();
        closeDeckStarterModal();
        closeDeckBackupModal();
    }
});

function getHostedChildSettings(cur) {
    const base = cur || getLiveSettings();
    const hs = (base.hosted_settings && typeof base.hosted_settings === "object") ? base.hosted_settings : {};
    // Prefer the hosted action's real action-set ID (`CZB-##`, `CKB-##`, `CGB-##`, `STA-##`, `STR-##`, `FKG-##`)!
    return {
        ...hs,
        identifier: hs.identifier || base.identifier || "",
        instance_id: base.instance_id || hs.instance_id || "",
        pinned_to_slot: !!base.pinned_to_slot
    };
}

function postToHostedChild(data) {
    const frame = document.getElementById('hosted-action-frame');
    if (!frame || !frame.contentWindow || !mountedHostedAction || !hostedFrameReady) return;
    frame.contentWindow.postMessage({ __lcHostMsg: true, dir: 'toChild', data }, '*');
}

function pushSettingsToHostedChild() {
    if (!mountedHostedAction || !hostedFrameReady) return;
    const childSettings = getHostedChildSettings(getLiveSettings());
    postToHostedChild({ event: "didReceiveSettings", payload: { settings: childSettings } });
}

function unmountHostedAction() {
    const root = document.getElementById('pgn-hud-root');
    if (root) root.classList.remove('hosting-mode');
    const changeBtn = document.getElementById('btn-change-action');
    if (changeBtn) changeBtn.style.display = 'none';
    const frame = document.getElementById('hosted-action-frame');
    if (frame && mountedHostedAction) {
        frame.src = "about:blank";
    }
    mountedHostedAction = "";
    hostedFrameReady = false;
}

function syncHostedActionView(cur) {
    const root = document.getElementById('pgn-hud-root');
    const changeBtn = document.getElementById('btn-change-action');
    const frame = document.getElementById('hosted-action-frame');
    const actionKey = cur.hosted_action || "";
    const meta = HOSTED_ACTION_META[actionKey];

    if (cur.nav_mode !== 'hosted' || !meta || choosingActionOverlay) {
        if (root) root.classList.remove('hosting-mode');
        if (changeBtn) changeBtn.style.display = 'none';
        if (cur.nav_mode !== 'hosted' || !meta) {
            unmountHostedAction();
        }
        return false;
    }

    if (root) root.classList.add('hosting-mode');
    if (changeBtn) changeBtn.style.display = 'inline-flex';

    if (mountedHostedAction !== actionKey) {
        mountedHostedAction = actionKey;
        hostedFrameReady = false;
        const qs = new URLSearchParams({
            hosted: "1",
            action: actionKey,
            uuid: pluginUUID || "hosted",
            v: "1170"
        });
        if (frame) frame.src = `${meta.file}?${qs.toString()}`;
    } else if (hostedFrameReady) {
        pushSettingsToHostedChild();
    }
    return true;
}

function openActionChooser() {
    if (deckMapOpen) toggleDeckMap(false);
    choosingActionOverlay = true;
    syncUI();
}

function mountRealAction(actionKey) {
    const meta = HOSTED_ACTION_META[actionKey];
    if (!meta) return;
    const cur = getLiveSettings();
    const sameAction = (cur.nav_mode === 'hosted' && cur.hosted_action === actionKey && cur.hosted_settings);
    choosingActionOverlay = false;

    if (sameAction) {
        syncUI();
        return;
    }

    cur.nav_mode = 'hosted';
    cur.hosted_action = actionKey;
    // Clear identifier so Rust allocates a real ID from THIS action's numbering set
    // (CZB-##, CKB-##, CGB-##, STA-##, STR-##, FKG-##) instead of reusing PGN-##!
    cur.identifier = "";
    const initChild = {
        identifier: "",
        instance_id: cur.instance_id,
        pinned_to_slot: !!cur.pinned_to_slot,
        default_icons_initialized: false
    };
    if (actionKey === 'stats') {
        initChild.display_stat = 'None';
        initChild.default_icons_initialized = true;
    }
    cur.hosted_settings = initChild;
    cur.img_default = "";
    cur.img_pressed = "";
    cur.img_toggle = "";
    cur.auto_default_icon = false;
    cur.auto_pressed_icon = false;

    SettingsManager.logToPlugin(`Page Nav: mounted hosted action '${actionKey}' on '${activePage}'`, "PAGE", "INFO");
    commitSettings(cur, false, false);
}

// Bridge messages from the mounted REAL action PI iframe (`Citizen_Key.html`, `Custom_Key.html`,
// `Custom_Group.html`, `Statistics.html`, `Start_Game.html`, `Task_Kill.html`) through Page_Nav's
// single live OpenDeck WebSocket!
window.addEventListener('message', (event) => {
    const wrapper = event.data;
    if (!wrapper || !wrapper.__lcHostMsg) return;

    if (wrapper.dir === 'childReady') {
        if (wrapper.actionKey === mountedHostedAction) {
            hostedFrameReady = true;
            pushSettingsToHostedChild();
            if (lastGlobalSettings && Object.keys(lastGlobalSettings).length > 0) {
                postToHostedChild({ event: "didReceiveGlobalSettings", payload: { settings: lastGlobalSettings } });
            }
        }
        return;
    }

    if (wrapper.dir !== 'toParent') return;
    const msg = wrapper.data;
    if (!msg || typeof msg !== 'object') return;
    const actionKey = wrapper.actionKey || mountedHostedAction;
    if (!HOSTED_ACTION_META[actionKey]) return;

    if (msg.event === 'registerPropertyInspector') {
        return;
    }
    if (msg.event === 'getSettings') {
        pushSettingsToHostedChild();
        return;
    }
    if (msg.event === 'getGlobalSettings') {
        if (lastGlobalSettings && Object.keys(lastGlobalSettings).length > 0) {
            postToHostedChild({ event: "didReceiveGlobalSettings", payload: { settings: lastGlobalSettings } });
        }
        if (websocket && websocket.readyState === 1 && pluginUUID) {
            websocket.send(JSON.stringify({ event: "getGlobalSettings", context: pluginUUID }));
        }
        return;
    }
    if (msg.event === 'setSettings') {
        const cur = getLiveSettings();
        const childPayload = (msg.payload && typeof msg.payload === 'object') ? msg.payload : {};
        const realId = childPayload.identifier || cur.hosted_settings?.identifier || cur.identifier || "";
        cur.nav_mode = 'hosted';
        cur.hosted_action = actionKey;
        cur.identifier = realId;
        cur.pinned_to_slot = !!childPayload.pinned_to_slot;
        cur.hosted_settings = {
            ...childPayload,
            identifier: realId,
            instance_id: cur.instance_id,
            pinned_to_slot: cur.pinned_to_slot
        };
        cur.img_default = cur.hosted_settings.img_default || "";
        cur.img_pressed = cur.hosted_settings.img_pressed || "";
        cur.img_toggle = cur.hosted_settings.img_toggle || "";
        cur.auto_default_icon = !!cur.hosted_settings.auto_default_icon;
        cur.auto_pressed_icon = !!cur.hosted_settings.auto_pressed_icon;
        persistPageNavSettings(cur);
        return;
    }
    if (msg.event === 'setImage') {
        if (websocket && websocket.readyState === 1 && pluginUUID) {
            websocket.send(JSON.stringify({
                event: "setImage",
                context: pluginUUID,
                payload: msg.payload || {}
            }));
        }
        return;
    }
    if (msg.event === 'setGlobalSettings') {
        lastGlobalSettings = msg.payload || {};
        SettingsManager.globalSettings = lastGlobalSettings;
        if (websocket && websocket.readyState === 1 && pluginUUID) {
            websocket.send(JSON.stringify({
                event: "setGlobalSettings",
                context: pluginUUID,
                payload: msg.payload || {}
            }));
        }
        return;
    }
    if (msg.event === 'sendToPlugin') {
        const inner = msg.payload || {};
        if (inner.event === 'togglePinSlot') {
            const wantPin = !!inner.payload?.pinned;
            const cur = getLiveSettings();
            const realId = inner.payload?.settings?.identifier || cur.hosted_settings?.identifier || cur.identifier || "";
            cur.nav_mode = 'hosted';
            cur.hosted_action = actionKey;
            cur.identifier = realId;
            cur.pinned_to_slot = wantPin;
            if (_pgnIsOverride) cur.__lc_virtual_nav = true;
            if (inner.payload?.settings && typeof inner.payload.settings === 'object') {
                cur.hosted_settings = {
                    ...inner.payload.settings,
                    identifier: realId,
                    instance_id: cur.instance_id,
                    pinned_to_slot: wantPin
                };
            }
            lastSettings = cur;
            SettingsManager.lastSettings = cur;
            SettingsManager.sendMessageToPlugin('togglePinSlot', {
                pinned: wantPin,
                settings: cur
            });
            return;
        }
        if (websocket && websocket.readyState === 1 && pluginUUID) {
            websocket.send(JSON.stringify({
                event: "sendToPlugin",
                context: pluginUUID,
                payload: inner
            }));
        }
    }
});

function syncUI() {
    const cur = getLiveSettings();
    const k = cur.nav_mode || "";

    const yBanner = document.getElementById('yielded-arrow-banner');
    if (yBanner) {
        if (yieldedPinnedArrow) {
            const dirName = yieldedPinnedArrow === 'next' ? 'Next' : 'Previous';
            const icoPin = window.HUDIcons ? HUDIcons.svg('pin', 11) : '';
            yBanner.innerHTML = `${icoPin} Pinned ${dirName} arrow hidden on this 1-page screen — assign any action here! (Returns automatically on 2+ pages)`;
            yBanner.style.display = 'block';
        } else {
            yBanner.style.display = 'none';
        }
    }

    // If this virtual page slot hosts a REAL Linux Citizen action (and user isn't swapping),
    // mount the real PI iframe seamlessly and skip nav controls!
    if (syncHostedActionView(cur)) {
        return;
    }

    const isStep = (k === 'next' || k === 'prev');
    const showActionPicker = choosingActionOverlay || k === '';

    document.getElementById('mode-home')?.classList.toggle('active', !choosingActionOverlay && k === 'home');
    document.getElementById('mode-step')?.classList.toggle('active', !choosingActionOverlay && isStep);
    document.getElementById('mode-category')?.classList.toggle('active', !choosingActionOverlay && k === 'category');
    document.getElementById('mode-action')?.classList.toggle('active', showActionPicker);

    document.getElementById('panel-blank').style.display = showActionPicker ? 'block' : 'none';
    document.getElementById('panel-home').style.display = (!choosingActionOverlay && k === 'home') ? 'flex' : 'none';
    document.getElementById('panel-category').style.display = (!choosingActionOverlay && k === 'category') ? 'flex' : 'none';
    document.getElementById('panel-step').style.display = (!choosingActionOverlay && isStep) ? 'flex' : 'none';
    document.getElementById('opt-back-home-label').style.display = k === 'prev' ? 'inline-flex' : 'none';
    const homeLastLbl = document.getElementById('opt-home-last-label');
    if (homeLastLbl) homeLastLbl.style.display = k === 'next' ? 'inline-flex' : 'none';

    document.getElementById('dir-prev')?.classList.toggle('active', k === 'prev');
    document.getElementById('dir-next')?.classList.toggle('active', k === 'next');

    // FOR HUMANS: Only show Icon Text & 40-icon category gallery in Category mode — NEVER in
    // Home mode, so a Home button can never accidentally look like a Flying/Category button!
    const showLabelAndGallery = (!choosingActionOverlay && k === 'category');
    document.getElementById('row-label-input').style.display = showLabelAndGallery ? 'flex' : 'none';
    document.getElementById('gallery-card').style.display = showLabelAndGallery ? 'flex' : 'none';

    const blankName = document.getElementById('blank-page-name');
    if (blankName) blankName.textContent = activePageDisplay;

    const homeInp = document.getElementById('home-pages-input');
    if (homeInp && document.activeElement !== homeInp) homeInp.value = homePagesCount;

    const secInp = document.getElementById('section-name-input');
    if (secInp && document.activeElement !== secInp) secInp.value = cur.section_name;
    const pgInp = document.getElementById('page-count-input');
    if (pgInp && document.activeElement !== pgInp) {
        const liveKnown = (k === 'category') ? getKnownSectionPageCount(cur.section_name) : null;
        pgInp.value = liveKnown !== null ? liveKnown : cur.page_count;
    }

    renderCategoryTrigger();

    const lblInp = document.getElementById('label-input');
    if (lblInp && document.activeElement !== lblInp) lblInp.value = cur.label;

    document.getElementById('wrap-around-check').checked = cur.wrap_around;
    document.getElementById('back-home-check').checked = cur.back_to_home_on_first;
    const homeLastChk = document.getElementById('home-last-check');
    if (homeLastChk) homeLastChk.checked = cur.go_home_on_last;

    if (isStep) {
        const previewEl = document.getElementById('step-live-preview');
        if (previewEl) previewEl.textContent = computeLocalStepPreview(k === 'next', cur.wrap_around, cur.back_to_home_on_first, cur.go_home_on_last);
    }

    document.querySelectorAll('.icon-choice').forEach(el => {
        el.classList.toggle('selected', el.dataset.key === cur.icon_key);
    });
}

function computeLocalStepPreview(forward, wrapAround, backToHomeOnFirst, goHomeOnLast) {
    const curObj = allPages.find(p => p.id === activePage);
    if (!curObj || curObj.section === "__home__") {
        const hp = curObj?.page || 1;
        const htot = Math.max(hp, homePagesCount || 1);
        if (htot <= 1) {
            return "Home 1/1  •  Single Page";
        }
        if (forward) {
            if (hp < htot) return `Home ${hp}/${htot}  →  ${hp + 1}`;
            return wrapAround ? `Home ${hp}/${htot}  →  1 (Wrap)` : `Home ${hp}/${htot}  •  End`;
        } else {
            if (hp > 1) return `Home ${hp}/${htot}  →  ${hp - 1}`;
            return wrapAround ? `Home 1/${htot}  →  ${htot} (Wrap)` : `Home 1/${htot}  •  Start`;
        }
    }
    const cur = curObj.page || 1;
    const tot = Math.max(cur, curObj.total || 1);
    if (tot <= 1) {
        if (forward && goHomeOnLast) return `${curObj.section} 1/1  →  Home`;
        if (!forward && backToHomeOnFirst) return `${curObj.section} 1/1  →  Home`;
        return `${curObj.section} 1/1  •  Single Page`;
    }
    if (forward) {
        if (cur < tot) return `${curObj.section} ${cur}/${tot}  →  ${cur + 1}`;
        if (goHomeOnLast) return `${curObj.section} ${cur}/${tot}  →  Home`;
        if (wrapAround) return `${curObj.section} ${cur}/${tot}  →  1 (Wrap)`;
        return `${curObj.section} ${cur}/${tot}  •  End`;
    } else {
        if (cur > 1) return `${curObj.section} ${cur}/${tot}  →  ${cur - 1}`;
        if (backToHomeOnFirst) return `${curObj.section} 1/${tot}  →  Home`;
        if (wrapAround) return `${curObj.section} 1/${tot}  →  ${tot} (Wrap)`;
        return `${curObj.section} 1/${tot}  •  Start`;
    }
}

function buildIconGallery() {
    const grid = document.getElementById('icon-gallery');
    if (!grid) return;
    grid.innerHTML = "";

    ICON_GALLERY.forEach(item => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'icon-choice';
        btn.dataset.key = item.key;
        btn.title = `${item.title} — Click to apply this Style 5 OLED icon`;

        const img = document.createElement('img');
        img.alt = item.title;
        img.src = getPureGlyphPreviewUri(item.key, true);
        btn.appendChild(img);

        btn.onclick = () => selectSuggestedIcon(item.key);
        grid.appendChild(btn);
    });
}

function switchActivePage(pageId) {
    if (deckMapOpen) {
        deckMapPreviewPage = pageId;
    }
    SettingsManager.logToPlugin(`Page Nav: switched active page -> '${pageId}'`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("switchVirtualPage", { page_id: pageId });
}

function clearCurrentPageSlot() {
    choosingActionOverlay = false;
    unmountHostedAction();
    SettingsManager.logToPlugin(`Page Nav: cleared slot on '${activePage}'`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("clearVirtualSlot");
    showToast(`Cleared slot on ${activePageDisplay}`);
}

function stepHomePages(delta) {
    const inp = document.getElementById('home-pages-input');
    const curVal = parseInt(inp?.value, 10) || homePagesCount || 1;
    const nextVal = Math.max(1, Math.min(20, curVal + delta));
    if (inp) inp.value = nextVal;
    onHomePagesChanged();
}

function onHomePagesChanged() {
    const raw = parseInt(document.getElementById('home-pages-input')?.value, 10);
    if (!Number.isFinite(raw)) return;
    homePagesCount = Math.max(1, Math.min(20, raw));
    SettingsManager.logToPlugin(`Page Nav: Home pages set -> ${homePagesCount}`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("setHomePages", { page_count: homePagesCount });
    showToast(`Home Pages set to ${homePagesCount}`);
}

function setSlotMode(mode) {
    choosingActionOverlay = false;
    unmountHostedAction();
    SettingsManager.logToPlugin(`Page Nav: set slot mode -> '${mode}'`, "PAGE", "INFO");
    const cur = getLiveSettings();
    cur.hosted_action = "";
    cur.hosted_settings = null;
    // Clear identifier when leaving a hosted action so Rust restores its PGN-## navigation ID!
    if (cur.identifier && !cur.identifier.startsWith("PGN-")) {
        cur.identifier = "";
    }

    if (mode === 'home') {
        cur.nav_mode = 'home';
        cur.label = "HOME";
        cur.icon_key = "home";
        commitSettings(cur, true, true);
    } else if (mode === 'step') {
        const wasStep = (cur.nav_mode === 'prev' || cur.nav_mode === 'next');
        const dir = wasStep ? cur.nav_mode : 'next';
        if (!wasStep) {
            // Fresh Next / Prev buttons ALWAYS start with Wrap Around & Go Home toggles OFF!
            cur.wrap_around = false;
            cur.back_to_home_on_first = false;
            cur.go_home_on_last = false;
            lastSettings = cur;
            SettingsManager.lastSettings = cur;
        }
        setStepDirection(dir);
    } else if (mode === 'category') {
        cur.nav_mode = 'category';
        if (!cur.section_name) {
            cur.section_name = "Flying";
            cur.label = "FLYING";
            cur.icon_key = "flight_move";
            cur.page_count = 1;
        } else {
            cur.label = cur.section_name.toUpperCase();
            if (!cur.icon_key || cur.icon_key === "home" || cur.icon_key === "next_page" || cur.icon_key === "prev_page") {
                const preset = SUGGESTED_CATEGORIES.find(c => c.name.toLowerCase() === cur.section_name.trim().toLowerCase());
                cur.icon_key = preset ? preset.icon : "flight_move";
            }
            const knownCnt = getKnownSectionPageCount(cur.section_name);
            if (knownCnt !== null) cur.page_count = knownCnt;
        }
        commitSettings(cur, true, true);
        SettingsManager.sendMessageToPlugin("upsertVirtualSection", {
            section_name: cur.section_name,
            page_count: cur.page_count,
            icon_key: cur.icon_key
        });
    }
}

function setStepDirection(dir) {
    const cur = getLiveSettings();
    cur.nav_mode = dir === 'prev' ? 'prev' : 'next';
    cur.label = dir === 'prev' ? "PREV PAGE" : "NEXT PAGE";
    cur.icon_key = dir === 'prev' ? "prev_page" : "next_page";
    cur.auto_default_icon = true;
    cur.auto_pressed_icon = true;
    SettingsManager.logToPlugin(`Page Nav: step direction -> '${cur.nav_mode}'`, "PAGE", "INFO");
    commitSettings(cur, false, false);
}

function onSuggestedCategoryPicked(catName) {
    if (!catName) return;
    SettingsManager.logToPlugin(`Page Nav: picked suggested category '${catName}'`, "PAGE", "INFO");
    const cur = getLiveSettings();
    const preset = SUGGESTED_CATEGORIES.find(c => c.name === catName);
    cur.nav_mode = "category";
    cur.section_name = catName === "Custom" ? "" : catName;
    if (preset) {
        cur.label = preset.label;
        cur.icon_key = preset.icon;
    }
    // Preserve an existing category's configured page count instead of wiping it with the
    // previous category's input value; brand-new categories start cleanly at 1 page!
    const existingCount = cur.section_name ? getKnownSectionPageCount(cur.section_name) : null;
    cur.page_count = existingCount !== null ? existingCount : 1;
    commitSettings(cur, true, true);
    if (cur.section_name) {
        SettingsManager.sendMessageToPlugin("upsertVirtualSection", {
            section_name: cur.section_name,
            page_count: cur.page_count,
            icon_key: cur.icon_key
        });
    }
    if (catName === "Custom") {
        const inp = document.getElementById('section-name-input');
        if (inp) inp.focus();
    }
}

function stepPageCount(delta) {
    const inp = document.getElementById('page-count-input');
    const curVal = parseInt(inp?.value, 10) || getLiveSettings().page_count || 1;
    const nextVal = Math.max(1, Math.min(20, curVal + delta));
    if (inp) inp.value = nextVal;
    onPageCountChanged();
}

function onPageCountChanged() {
    const cur = getLiveSettings();
    const raw = parseInt(document.getElementById('page-count-input')?.value, 10);
    if (!Number.isFinite(raw)) return;
    cur.page_count = Math.max(1, Math.min(20, raw));
    const sec = (cur.section_name || cur.label || "Custom").trim();
    SettingsManager.logToPlugin(`Page Nav: category '${sec}' pages set -> ${cur.page_count}`, "PAGE", "INFO");
    commitSettings(cur, false, false);
    SettingsManager.sendMessageToPlugin("upsertVirtualSection", {
        section_name: sec,
        page_count: cur.page_count,
        icon_key: cur.icon_key
    });
    showToast(`${sec} set to ${cur.page_count} ${cur.page_count === 1 ? 'page' : 'pages'}`);
}

function onSectionInput() {
    const cur = getLiveSettings();
    const val = document.getElementById('section-name-input').value;
    const prevAuto = (cur.section_name || "").trim().toUpperCase();
    cur.section_name = val;
    if (!cur.label || cur.label.trim().toUpperCase() === prevAuto) {
        cur.label = val.trim().toUpperCase();
        const lblInp = document.getElementById('label-input');
        if (lblInp) lblInp.value = cur.label;
    }
    lastSettings = cur;
    SettingsManager.lastSettings = cur;
    renderCategoryTrigger();
    scheduleSave(true);
}

/**
 * Registers the finished category name in `deck.sections` only once the user finishes typing
 * (blur / Enter / Open), preventing partial-word ghost sections!
 */
function onSectionCommit() {
    const cur = getLiveSettings();
    const sec = (document.getElementById('section-name-input')?.value || "").trim();
    if (!sec) return;
    cur.section_name = sec;
    SettingsManager.logToPlugin(`Page Nav: committed category '${sec}' (${cur.page_count}p)`, "PAGE", "INFO");
    commitSettings(cur, true, false);
    SettingsManager.sendMessageToPlugin("upsertVirtualSection", {
        section_name: sec,
        page_count: cur.page_count,
        icon_key: cur.icon_key
    });
}

function onLabelInput() {
    const cur = getLiveSettings();
    cur.label = document.getElementById('label-input').value;
    lastSettings = cur;
    SettingsManager.lastSettings = cur;
    scheduleSave(true);
}

function jumpToConfiguredSection() {
    clearTimeout(saveDebounceTimer);
    const cur = getLiveSettings();
    const sec = (document.getElementById('section-name-input')?.value || cur.section_name || cur.label || "Custom").trim();
    const pages = Math.max(1, Math.min(20, parseInt(document.getElementById('page-count-input')?.value, 10) || 1));
    cur.nav_mode = "category";
    cur.section_name = sec;
    cur.page_count = pages;
    commitSettings(cur, true, false);
    SettingsManager.sendMessageToPlugin("upsertVirtualSection", { section_name: sec, page_count: pages, icon_key: cur.icon_key });
    // Wait cleanly for setSettings to commit on the current page BEFORE jumping to `sec::1`
    setTimeout(() => {
        SettingsManager.sendMessageToPlugin("switchVirtualPage", { page_id: `${sec}::1` });
    }, 180);
}

function selectSuggestedIcon(iconKey) {
    const cur = getLiveSettings();
    cur.icon_key = iconKey;
    SettingsManager.logToPlugin(`Page Nav: selected OLED icon '${iconKey}'`, "ICON", "INFO");
    commitSettings(cur, true, true);
}

function scheduleSave(regenerateIcons = false) {
    clearTimeout(saveDebounceTimer);
    saveDebounceTimer = setTimeout(() => saveCurrentBinding(regenerateIcons), 260);
}

function saveCurrentBinding(regenerateIcons = false, forceIcons = false) {
    const cur = getLiveSettings();
    if (cur.nav_mode === 'category') {
        cur.page_count = Math.max(1, Math.min(20, parseInt(document.getElementById('page-count-input')?.value, 10) || 1));
    }
    if (cur.nav_mode === 'next' || cur.nav_mode === 'prev') {
        cur.wrap_around = !!document.getElementById('wrap-around-check')?.checked;
        cur.back_to_home_on_first = !!document.getElementById('back-home-check')?.checked;
        cur.go_home_on_last = !!document.getElementById('home-last-check')?.checked;
    }
    commitSettings(cur, regenerateIcons, forceIcons);
}

function persistPageNavSettings(cur) {
    if (_pgnIsOverride) {
        cur.__lc_virtual_nav = true;
    }
    lastSettings = cur;
    SettingsManager.lastSettings = cur;
    SettingsManager.propagateSettings();

    if (_pgnIsOverride) {
        SettingsManager.sendMessageToPlugin("setVirtualSlotOverride", cur);
        return;
    }
    if (websocket && websocket.readyState === 1 && pluginUUID) {
        websocket.send(JSON.stringify({
            event: "setSettings",
            context: pluginUUID,
            payload: cur
        }));
    }
}

function commitSettings(cur, regenerateIcons = false, forceIcons = false) {
    if (
        regenerateIcons &&
        cur.nav_mode &&
        cur.nav_mode !== 'next' &&
        cur.nav_mode !== 'prev' &&
        window.SCIconGenerator &&
        typeof window.SCIconGenerator.generatePageNavIcons === "function"
    ) {
        const displayLabel = cur.label || cur.section_name || cur.nav_mode.toUpperCase();
        const icons = window.SCIconGenerator.generatePageNavIcons(cur.icon_key, displayLabel);
        if (forceIcons || !cur.img_default || cur.auto_default_icon) {
            cur.img_default = icons.defaultUri;
            cur.auto_default_icon = true;
        }
        if (forceIcons || !cur.img_pressed || cur.auto_pressed_icon) {
            cur.img_pressed = icons.pressedUri;
            cur.auto_pressed_icon = true;
        }
    }

    persistPageNavSettings(cur);
    syncUI();
}

function showToast(msg, isError = false) {
    const el = document.getElementById('nav-toast');
    if (!el) return;
    el.textContent = msg;
    el.style.borderColor = isError ? 'rgba(251, 113, 133, 0.65)' : 'rgba(52, 211, 153, 0.55)';
    el.style.color = isError ? '#fda4af' : 'var(--od-green)';
    el.style.display = 'block';
    clearTimeout(window._pgnToastTimer);
    window._pgnToastTimer = setTimeout(() => { el.style.display = 'none'; }, 2800);
}

/* =========================================================================================
 * VISUAL VIRTUAL DECK MAP (OVERVIEW, DRAG-SWAP, CROSS-PAGE COPY, PIN/CLEAR, BACKUP/RESTORE)
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * Lets you see your entire Stream Deck layout for ANY virtual page right inside Page Navigator,
 * drag keys to swap spots, copy keys/dials across pages, pin/unpin or clear any slot remotely,
 * jump your physical deck to any previewed page, or export/import your whole virtual deck as JSON.
 *
 * FOR FUTURE AIs:
 * - Toggles `.deckmap-mode` on `#pgn-hud-root` so it works identically in standalone PageNav,
 *   hosted-action mode, and morphed standalone actions (`Page_Nav.html?override=1`).
 * - Never mutates `linux_citizen_pages.json` locally; all edits flow through Rust `common_events()`
 *   which replies with a fresh `deckMapSnapshot` + `deckMapResult` toast.
 * ========================================================================================= */

function toggleDeckMap(forceState) {
    const next = (typeof forceState === 'boolean') ? forceState : !deckMapOpen;
    deckMapOpen = next;
    const root = document.getElementById('pgn-hud-root');
    const btn = document.getElementById('btn-deck-map');
    if (root) root.classList.toggle('deckmap-mode', deckMapOpen);
    if (btn) btn.classList.toggle('active', deckMapOpen);

    if (deckMapOpen) {
        closeCategoryMenu();
        closeDeleteMenu();
        if (!deckMapPreviewPage) deckMapPreviewPage = activePage || "home";
        requestDeckMap(deckMapPreviewPage);
    }
}

function requestDeckMap(previewPage) {
    const target = previewPage || deckMapPreviewPage || activePage || "home";
    deckMapPreviewPage = target;
    SettingsManager.sendMessageToPlugin("requestDeckMapSnapshot", { preview_page: target });
}

function resolveDeckMapIcon(iconUri) {
    if (!iconUri || typeof iconUri !== 'string') return "";
    if (iconUri.startsWith("data:image")) return iconUri;
    if (DECK_MAP_DEFAULT_ICONS[iconUri]) return DECK_MAP_DEFAULT_ICONS[iconUri];
    return "";
}

function findSelectedDeckMapTile() {
    if (!deckMapData || !deckMapSelectedId) return null;
    const all = [...(deckMapData.keys || []), ...(deckMapData.dials || [])];
    return all.find(t => t.instance_id === deckMapSelectedId) || null;
}

function renderDeckMap() {
    if (!deckMapData) return;
    const pages = Array.isArray(deckMapData.pages) ? deckMapData.pages : [];
    const keys = Array.isArray(deckMapData.keys) ? deckMapData.keys : [];
    const dials = Array.isArray(deckMapData.dials) ? deckMapData.dials : [];
    const liveActive = deckMapData.active_page || activePage || "home";
    const preview = deckMapData.preview_page || liveActive;
    deckMapPreviewPage = preview;

    // 1. Page Pills Strip
    const pillsEl = document.getElementById('dm-page-pills');
    if (pillsEl) {
        pillsEl.innerHTML = "";
        pages.forEach(p => {
            const b = document.createElement('button');
            b.type = 'button';
            b.className = 'dm-pill' + (p.id === preview ? ' active' : '');
            if (p.id === liveActive) {
                const dot = document.createElement('span');
                dot.className = 'dm-live-dot';
                dot.title = 'Currently active on physical Stream Deck';
                b.appendChild(dot);
            }
            const lbl = document.createElement('span');
            lbl.textContent = p.label || p.id;
            b.appendChild(lbl);
            b.title = p.id === liveActive
                ? `${p.label} (Live on Stream Deck)`
                : `Preview ${p.label} in Deck Map`;
            b.onclick = () => requestDeckMap(p.id);
            pillsEl.appendChild(b);
        });
    }

    // 2. Jump Deck button + Starter status + optional "+ Fill Empty (N)" button
    const starterBtn = document.getElementById('dm-starter-btn');
    if (starterBtn) {
        starterBtn.classList.toggle('has-profile', !!deckMapData.sc_profile_exists);
    }
    syncDeckStarterModal();

    const jumpBtn = document.getElementById('dm-jump-btn');
    if (jumpBtn) {
        jumpBtn.style.display = (preview !== liveActive) ? 'inline-flex' : 'none';
    }
    const openKeyCount = [...keys, ...dials].filter(k => (k.unmounted || k.staged) && !k.is_external).length;
    const fillBtn = document.getElementById('dm-fill-btn');
    if (fillBtn) {
        fillBtn.style.display = openKeyCount > 0 ? 'inline-flex' : 'none';
        fillBtn.textContent = `+ Fill Empty (${openKeyCount})`;
    }
    if (openKeyCount === 0) {
        toggleFillEmptyConfirm(false);
    }

    // 3. Keypad Grid (matches real Stream Deck hardware columns: 3x2 Mini, 4x2 Plus, 5x3 MK.2, 6..8 XL)
    const keysEl = document.getElementById('dm-keys-grid');
    if (keysEl) {
        const cols = keys.length <= 6 ? 3 : (keys.length <= 8 ? 4 : (keys.length <= 15 ? 5 : (keys.length <= 24 ? 6 : 8)));
        keysEl.style.setProperty('--dm-cols', String(cols));
        keysEl.innerHTML = "";

        if (keys.length === 0) {
            const emptyMsg = document.createElement('div');
            emptyMsg.className = 'dm-action-hint';
            emptyMsg.style.gridColumn = '1 / -1';
            emptyMsg.textContent = 'No Linux Citizen keys detected on this device yet.';
            keysEl.appendChild(emptyMsg);
        } else {
            keys.forEach(tile => {
                const el = buildDeckMapTileElement(tile, false, preview);
                keysEl.appendChild(el);
            });
            if (window.SmoothDrag && typeof window.SmoothDrag.enableSwapGrid === 'function') {
                window.SmoothDrag.enableSwapGrid(keysEl, {
                    itemSelector: '.dm-tile',
                    canDrag: (el) => el.dataset.isExternal !== '1' && el.dataset.isUnmounted !== '1' && el.dataset.isBlank !== '1',
                    canDrop: (dst, src) => dst !== src && dst.dataset.isExternal !== '1',
                    onSwap: (srcEl, dstEl) => {
                        const slotA = srcEl.dataset.instanceId;
                        const slotB = dstEl.dataset.instanceId;
                        if (!slotA || !slotB || slotA === slotB) return;
                        deckMapSelectedId = slotB;
                        SettingsManager.logToPlugin(`Deck Map: swapping ${slotA} <-> ${slotB} on '${preview}'`, "PAGE", "INFO");
                        SettingsManager.sendMessageToPlugin("swapVirtualSlots", {
                            page_id: preview,
                            slot_a: slotA,
                            slot_b: slotB
                        });
                    }
                });
            }
        }
    }

    // 4. Dials Strip (shown only when physical dials exist — with smooth FLIP drag-swap!)
    const dialsSec = document.getElementById('dm-dials-section');
    const dialsEl = document.getElementById('dm-dials-grid');
    if (dialsSec && dialsEl) {
        if (dials.length > 0) {
            dialsSec.style.display = 'flex';
            dialsEl.innerHTML = "";
            dials.forEach(tile => {
                dialsEl.appendChild(buildDeckMapTileElement(tile, true, preview));
            });
            if (window.SmoothDrag && typeof window.SmoothDrag.enableSwapGrid === 'function') {
                window.SmoothDrag.enableSwapGrid(dialsEl, {
                    itemSelector: '.dm-tile',
                    canDrag: (el) => el.dataset.isExternal !== '1' && el.dataset.isUnmounted !== '1' && el.dataset.isBlank !== '1',
                    canDrop: (dst, src) => dst !== src && dst.dataset.isExternal !== '1',
                    onSwap: (srcEl, dstEl) => {
                        const slotA = srcEl.dataset.instanceId;
                        const slotB = dstEl.dataset.instanceId;
                        if (!slotA || !slotB || slotA === slotB) return;
                        deckMapSelectedId = slotB;
                        SettingsManager.logToPlugin(`Deck Map: swapping ${slotA} <-> ${slotB} on '${preview}'`, "PAGE", "INFO");
                        SettingsManager.sendMessageToPlugin("swapVirtualSlots", {
                            page_id: preview,
                            slot_a: slotA,
                            slot_b: slotB
                        });
                    }
                });
            }
        } else {
            dialsSec.style.display = 'none';
        }
    }

    // Keep selection valid across page switches / refreshes
    if (deckMapSelectedId && !findSelectedDeckMapTile()) {
        deckMapSelectedId = "";
    }
    renderDeckMapActionBar();
}

function buildDeckMapTileElement(tile, isDial, previewPage) {
    const btn = document.createElement('button');
    btn.type = 'button';
    const isUnmounted = !!tile.unmounted;
    const isStaged = !!tile.staged;
    btn.className = 'dm-tile'
        + (isDial ? ' is-dial' : '')
        + (tile.is_blank ? ' is-blank' : '')
        + (isUnmounted ? ' is-unmounted' : '')
        + (isStaged ? ' is-staged' : '')
        + (tile.is_current ? ' is-current' : '')
        + (tile.instance_id === deckMapSelectedId ? ' selected' : '');

    btn.dataset.instanceId = tile.instance_id || '';
    btn.dataset.isBlank = tile.is_blank ? '1' : '0';
    btn.dataset.isUnmounted = isUnmounted ? '1' : '0';
    btn.dataset.isExternal = tile.is_external ? '1' : '0';
    btn.dataset.isStaged = isStaged ? '1' : '0';

    const tipParts = [tile.slot_label, tile.title];
    if (tile.identifier) tipParts.push(`[${tile.identifier}]`);
    if (isStaged) {
        tipParts.push('• Staged — drop Page Navigator onto this key in OpenDeck once to link it to hardware (or drag to another slot)');
    } else if (isUnmounted) {
        tipParts.push(tile.is_external
            ? '— Managed by another OpenDeck plugin'
            : '— Drag any action onto this fresh slot, or drop Page Navigator here in OpenDeck');
    } else {
        if (tile.pinned) tipParts.push('(Pinned)');
        else if (tile.yielded_arrow) tipParts.push('(Pinned arrow paused on 1-page screen)');
        if (!tile.is_blank) {
            tipParts.push(isDial
                ? '• Drag onto another dial to move/swap'
                : '• Drag onto any key slot to move/swap');
        }
    }
    btn.title = tipParts.join(' ');

    const icoSrc = resolveDeckMapIcon(tile.icon_uri);
    const pinIconHtml = tile.pinned
        ? `<span class="dm-tile-pin" title="Pinned across all pages">${window.HUDIcons ? HUDIcons.svg('pin', 9) : ''}</span>`
        : (tile.yielded_arrow
            ? `<span class="dm-tile-pin yielded" title="Pinned arrow paused on 1-page screen">${window.HUDIcons ? HUDIcons.svg('pin', 9) : ''}</span>`
            : '');

    if (isDial) {
        const icoWrap = document.createElement('div');
        icoWrap.className = 'dm-tile-ico';
        icoWrap.innerHTML = icoSrc
            ? `<img src="${icoSrc}" alt="">`
            : `<span style="display:inline-flex; opacity:0.45;">${window.HUDIcons ? HUDIcons.svg('dial', 12) : ''}</span>`;

        const meta = document.createElement('div');
        meta.className = 'dm-dial-meta';

        const hdr = document.createElement('div');
        hdr.className = 'dm-tile-hdr';
        hdr.innerHTML = `<span></span>${pinIconHtml}`;
        hdr.querySelector('span').textContent = tile.slot_label || 'Dial';

        const ttl = document.createElement('div');
        ttl.className = 'dm-tile-title';
        ttl.textContent = tile.title || 'Empty';

        const idEl = document.createElement('div');
        idEl.className = 'dm-tile-id';
        idEl.textContent = tile.identifier || 'Empty';

        meta.appendChild(hdr);
        meta.appendChild(ttl);
        meta.appendChild(idEl);
        btn.appendChild(icoWrap);
        btn.appendChild(meta);
    } else {
        const hdr = document.createElement('div');
        hdr.className = 'dm-tile-hdr';
        hdr.innerHTML = `<span></span>${pinIconHtml}`;
        hdr.querySelector('span').textContent = tile.slot_label || 'Key';

        const icoWrap = document.createElement('div');
        icoWrap.className = 'dm-tile-ico';
        icoWrap.innerHTML = icoSrc ? `<img src="${icoSrc}" alt="">` : `<span>${isUnmounted ? '·' : '+'}</span>`;

        const ttl = document.createElement('div');
        ttl.className = 'dm-tile-title';
        ttl.textContent = tile.title || 'Empty';

        const idEl = document.createElement('div');
        idEl.className = 'dm-tile-id';
        idEl.textContent = isStaged
            ? 'Link Key'
            : (tile.identifier || (isUnmounted ? 'Open Slot' : 'Empty'));

        btn.appendChild(hdr);
        btn.appendChild(icoWrap);
        btn.appendChild(ttl);
        btn.appendChild(idEl);
    }

    btn.onclick = () => {
        deckMapSelectedId = (deckMapSelectedId === tile.instance_id) ? "" : tile.instance_id;
        renderDeckMap();
    };
    return btn;
}

function renderDeckMapActionBar() {
    const hint = document.getElementById('dm-action-hint');
    const ctrls = document.getElementById('dm-action-controls');
    const tile = findSelectedDeckMapTile();
    if (!hint || !ctrls) return;

    if (!tile) {
        hint.textContent = 'Drag any key onto another (or a fresh Open Slot) to move/swap • Click to Copy, Pin, or Clear';
        hint.style.display = 'block';
        ctrls.style.display = 'none';
        return;
    }

    if (tile.unmounted) {
        hint.textContent = tile.is_external
            ? `${tile.slot_label} (${tile.title}) is managed by another OpenDeck plugin.`
            : `${tile.slot_label} is a fresh Open Slot — drag any key here to move it, then drop Page Navigator onto ${tile.slot_label} in OpenDeck to activate.`;
        hint.style.display = 'block';
        ctrls.style.display = 'none';
        return;
    }

    hint.style.display = 'none';
    ctrls.style.display = 'flex';

    const sumEl = document.getElementById('dm-sel-summary');
    if (sumEl) {
        sumEl.innerHTML = '';
        const span = document.createElement('span');
        span.textContent = `${tile.slot_label} — ${tile.title || 'Empty'}`;
        sumEl.appendChild(span);
        if (tile.identifier) {
            const code = document.createElement('code');
            code.textContent = tile.identifier;
            sumEl.appendChild(code);
        }
    }

    const pinBtn = document.getElementById('dm-btn-pin');
    if (pinBtn) {
        const isPinned = !!(tile.slot_pinned || tile.pinned);
        const ico = window.HUDIcons ? HUDIcons.svg(isPinned ? 'unpin' : 'pin', 11) : '';
        pinBtn.innerHTML = `${ico}<span>${isPinned ? 'Unpin' : 'Pin'}</span>`;
        pinBtn.style.borderColor = isPinned ? 'rgba(52, 211, 153, 0.5)' : '';
        pinBtn.style.color = isPinned ? 'var(--od-green)' : '';
        pinBtn.disabled = tile.is_blank && !isPinned;
    }

    const clrBtn = document.getElementById('dm-btn-clear');
    if (clrBtn) {
        clrBtn.disabled = tile.is_blank && !tile.slot_pinned;
    }

    // Populate target Page & matching-type Slot dropdowns for Copy
    const pageSel = document.getElementById('dm-copy-page');
    const slotSel = document.getElementById('dm-copy-slot');
    const copyBtn = document.getElementById('dm-btn-copy');
    const pages = (deckMapData && Array.isArray(deckMapData.pages)) ? deckMapData.pages : [];
    const pool = (tile.is_encoder ? (deckMapData?.dials || []) : (deckMapData?.keys || [])).filter(s => !s.is_external);

    if (pageSel) {
        const prevChoice = pageSel.value;
        pageSel.innerHTML = "";
        pages.forEach(p => {
            const opt = document.createElement('option');
            opt.value = p.id;
            opt.textContent = p.label || p.id;
            pageSel.appendChild(opt);
        });
        const otherPage = pages.find(p => p.id !== deckMapPreviewPage);
        if (prevChoice && pages.some(p => p.id === prevChoice)) {
            pageSel.value = prevChoice;
        } else if (otherPage) {
            pageSel.value = otherPage.id;
        } else if (pages.length > 0) {
            pageSel.value = pages[0].id;
        }
    }

    if (slotSel) {
        slotSel.innerHTML = "";
        pool.forEach(s => {
            const opt = document.createElement('option');
            opt.value = s.instance_id;
            opt.textContent = s.instance_id === tile.instance_id
                ? `${s.slot_label} (Same Spot)`
                : (s.unmounted ? `${s.slot_label} (Open Slot)` : s.slot_label);
            slotSel.appendChild(opt);
        });
        slotSel.value = tile.instance_id;
    }

    if (copyBtn) {
        copyBtn.disabled = !!tile.is_blank;
    }
}

function jumpDeckToPreviewPage() {
    if (!deckMapPreviewPage) return;
    SettingsManager.logToPlugin(`Deck Map: jump physical deck -> '${deckMapPreviewPage}'`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("switchVirtualPage", { page_id: deckMapPreviewPage });
    showToast(`Switched physical deck to ${deckMapPreviewPage}`);
}

function toggleFillEmptyConfirm(open) {
    const bar = document.getElementById('dm-fill-confirm');
    const txt = document.getElementById('dm-fill-confirm-text');
    if (!bar) return;
    if (!open) {
        bar.classList.remove('open');
        return;
    }
    const keys = (deckMapData && Array.isArray(deckMapData.keys)) ? deckMapData.keys : [];
    const dials = (deckMapData && Array.isArray(deckMapData.dials)) ? deckMapData.dials : [];
    const cnt = [...keys, ...dials].filter(k => (k.unmounted || k.staged) && !k.is_external).length;
    if (cnt <= 0) {
        bar.classList.remove('open');
        return;
    }
    if (txt) {
        txt.textContent = `Add blank Linux Citizen slots to ${cnt} empty OpenDeck key/dial${cnt === 1 ? '' : 's'}? Other plugins stay untouched. Reloads OpenDeck once.`;
    }
    bar.classList.add('open');
}

function confirmFillEmptyOpenDeckKeys() {
    toggleFillEmptyConfirm(false);
    SettingsManager.logToPlugin("Deck Map: confirmed + Fill Empty OpenDeck slots", "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("fillEmptyOpenDeckKeys");
    showToast("Filling empty OpenDeck slots with Page Navigator...");
}

function copySelectedTileToPage() {
    const tile = findSelectedDeckMapTile();
    if (!tile || tile.is_blank) return;
    const toPage = document.getElementById('dm-copy-page')?.value || deckMapPreviewPage;
    const toSlot = document.getElementById('dm-copy-slot')?.value || tile.instance_id;
    if (toPage === deckMapPreviewPage && toSlot === tile.instance_id) {
        showToast("Pick a different page or key to copy into", true);
        return;
    }
    SettingsManager.logToPlugin(`Deck Map: copying ${tile.slot_label} (${deckMapPreviewPage}) -> ${toSlot} (${toPage})`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("copyVirtualSlotToPage", {
        from_page: deckMapPreviewPage,
        to_page: toPage,
        from_slot: tile.instance_id,
        to_slot: toSlot,
        preview_page: deckMapPreviewPage
    });
}

function togglePinFromDeckMap() {
    const tile = findSelectedDeckMapTile();
    if (!tile) return;
    SettingsManager.logToPlugin(`Deck Map: toggle pin on ${tile.slot_label} (${deckMapPreviewPage})`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("deckMapTogglePin", {
        target_id: tile.instance_id,
        page_id: deckMapPreviewPage
    });
}

function clearFromDeckMap() {
    const tile = findSelectedDeckMapTile();
    if (!tile) return;
    SettingsManager.logToPlugin(`Deck Map: cleared ${tile.slot_label} on '${deckMapPreviewPage}'`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("deckMapClearSlot", {
        target_id: tile.instance_id,
        page_id: deckMapPreviewPage
    });
}

function openDeckBackupModal(mode) {
    const modal = document.getElementById('dm-backup-modal');
    const title = document.getElementById('dm-modal-title');
    const note = document.getElementById('dm-modal-note');
    const ta = document.getElementById('dm-backup-text');
    const expFoot = document.getElementById('dm-modal-foot-export');
    const impFoot = document.getElementById('dm-modal-foot-import');
    if (!modal || !ta) return;

    const isExport = mode === 'export';
    if (title) title.textContent = isExport ? 'Backup Virtual Deck Layout' : 'Restore Virtual Deck Layout';
    if (note) {
        note.textContent = isExport
            ? 'Exports all virtual pages, categories, pinned slots, and hosted actions for this deck. Portable across different Stream Decks!'
            : 'Paste a Linux Citizen Deck Map JSON (or load a .json file). Hardware device IDs are remapped automatically onto this deck.';
    }
    if (expFoot) expFoot.style.display = isExport ? 'flex' : 'none';
    if (impFoot) impFoot.style.display = isExport ? 'none' : 'flex';
    ta.readOnly = isExport;
    ta.value = isExport ? 'Generating backup JSON...' : '';
    const cBtn = document.getElementById('dm-btn-copy-json');
    const dBtn = document.getElementById('dm-btn-dl-json');
    if (cBtn) cBtn.disabled = isExport;
    if (dBtn) dBtn.disabled = isExport;
    modal.classList.add('open');

    if (isExport) {
        SettingsManager.sendMessageToPlugin("exportVirtualLayout");
    } else {
        setTimeout(() => ta.focus(), 40);
    }
}

function closeDeckBackupModal() {
    document.getElementById('dm-backup-modal')?.classList.remove('open');
}

function copyDeckBackupJson() {
    const ta = document.getElementById('dm-backup-text');
    if (!ta || !ta.value.trim()) return;
    if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(ta.value).then(() => {
            showToast("Copied layout JSON to clipboard");
        }).catch(() => {
            ta.select();
            document.execCommand('copy');
            showToast("Copied layout JSON to clipboard");
        });
    } else {
        ta.select();
        document.execCommand('copy');
        showToast("Copied layout JSON to clipboard");
    }
}

function downloadDeckBackupJson() {
    const ta = document.getElementById('dm-backup-text');
    if (!ta || !ta.value.trim()) return;
    const blob = new Blob([ta.value], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    const stamp = new Date().toISOString().slice(0, 10);
    a.href = url;
    a.download = `linux-citizen-deck-${stamp}.json`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    showToast("Downloaded virtual deck layout backup");
}

function handleDeckImportFile(event) {
    const file = event?.target?.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = (ev) => {
        const ta = document.getElementById('dm-backup-text');
        if (ta) ta.value = String(ev.target?.result || "");
        showToast(`Loaded ${file.name} — click Restore Layout`);
    };
    reader.readAsText(file);
    event.target.value = "";
}

function applyDeckImportJson() {
    const ta = document.getElementById('dm-backup-text');
    const raw = (ta?.value || "").trim();
    if (!raw) {
        showToast("Paste or load a JSON backup first", true);
        return;
    }
    try {
        JSON.parse(raw);
    } catch (_) {
        showToast("Invalid JSON — please check the backup file", true);
        return;
    }
    SettingsManager.logToPlugin(`Deck Map: importing layout backup (${raw.length} chars)`, "PAGE", "INFO");
    SettingsManager.sendMessageToPlugin("importVirtualLayout", { json: raw });
    closeDeckBackupModal();
}

/* =========================================================================================
 * DEDICATED "LINUX CITIZEN" PROFILE & STAR CITIZEN STARTER PACK MODAL
 *
 * FOR HUMANS:
 * Automatically creates (or lets you rebuild anytime) a dedicated "Linux Citizen" OpenDeck
 * profile tailored to your exact hardware (never touching your Default or other profiles!),
 * with a full Star Citizen Starter Pack or Blank Multi-Page Canvas.
 * ========================================================================================= */
let selectedStarterPreset = "starter";
let pendingStarterAction = null;

function openDeckStarterModal() {
    const modal = document.getElementById('dm-starter-modal');
    if (!modal) return;
    cancelStarterConfirm();
    syncDeckStarterModal();
    modal.classList.add('open');
}

function closeDeckStarterModal() {
    cancelStarterConfirm();
    document.getElementById('dm-starter-modal')?.classList.remove('open');
}

function cancelStarterConfirm() {
    pendingStarterAction = null;
    document.getElementById('dm-starter-confirm')?.classList.remove('open');
}

function requestStarterConfirm(message, fn) {
    const bar = document.getElementById('dm-starter-confirm');
    const txt = document.getElementById('dm-starter-confirm-text');
    if (!bar || !txt) {
        fn();
        return;
    }
    pendingStarterAction = fn;
    txt.textContent = message;
    bar.classList.add('open');
}

function confirmStarterAction() {
    const fn = pendingStarterAction;
    cancelStarterConfirm();
    if (typeof fn === 'function') fn();
}

function selectStarterPreset(preset) {
    selectedStarterPreset = (preset === 'blank') ? 'blank' : 'starter';
    document.getElementById('dm-opt-starter')?.classList.toggle('active', selectedStarterPreset === 'starter');
    document.getElementById('dm-opt-blank')?.classList.toggle('active', selectedStarterPreset === 'blank');
}

function syncDeckStarterModal() {
    if (!deckMapData) return;
    const exists = !!deckMapData.sc_profile_exists;
    const curProf = deckMapData.profile_name || "Default";

    const curPill = document.getElementById('dm-cur-profile-pill');
    if (curPill) curPill.textContent = `Profile: ${curProf}`;

    const statusPill = document.getElementById('dm-sc-profile-status');
    if (statusPill) {
        statusPill.textContent = exists ? (curProf === "Linux Citizen" ? "Active" : "Ready") : "Not Created";
        statusPill.classList.toggle('ready', exists);
    }

    const createLbl = document.getElementById('dm-btn-create-label');
    if (createLbl) {
        createLbl.textContent = exists ? 'Rebuild "Linux Citizen" Profile' : 'Create "Linux Citizen" Profile';
    }

    const instNote = document.getElementById('dm-instant-preset-note');
    if (instNote) {
        instNote.textContent = '';
        instNote.appendChild(document.createTextNode('Loads directly onto '));
        const strong = document.createElement('strong');
        strong.textContent = curProf;
        instNote.appendChild(strong);
        instNote.appendChild(document.createTextNode(' right now (<50ms, no OpenDeck reload).'));
    }
}

function doCreateLinuxCitizenProfile() {
    const exists = !!(deckMapData && deckMapData.sc_profile_exists);
    const run = () => {
        SettingsManager.logToPlugin(`Deck Map: creating/rebuilding 'Linux Citizen' profile (preset='${selectedStarterPreset}')`, "PAGE", "INFO");
        SettingsManager.sendMessageToPlugin("createLinuxCitizenProfile", {
            preset: selectedStarterPreset
        });
        closeDeckStarterModal();
        showToast('Building dedicated "Linux Citizen" profile...');
    };
    if (exists) {
        requestStarterConfirm('Overwrite your existing "Linux Citizen" profile with this preset? (Other profiles stay untouched.)', run);
    } else {
        run();
    }
}

function doApplyDeckPreset(preset) {
    const curProf = (deckMapData && deckMapData.profile_name) ? deckMapData.profile_name : "current";
    const msg = preset === 'starter'
        ? `Replace all virtual pages on "${curProf}" with the Star Citizen Starter Pack?`
        : `Clear all virtual pages on "${curProf}" to a Blank Canvas?`;
    requestStarterConfirm(msg, () => {
        SettingsManager.logToPlugin(`Deck Map: applying '${preset}' preset onto '${curProf}'`, "PAGE", "INFO");
        SettingsManager.sendMessageToPlugin("applyDeckPreset", { preset });
        closeDeckStarterModal();
        showToast(preset === 'starter' ? 'Loading Star Citizen Starter Pack...' : 'Resetting virtual deck to Blank Canvas...');
    });
}
