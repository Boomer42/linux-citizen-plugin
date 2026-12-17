/**
 * HUD_Icons.js — Custom Star Citizen Style 5 OLED Vector Icon System
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * Replaces generic OS emojis (gear, pin, trash, speaker, checkmarks, warnings, etc.) across every
 * Linux Citizen settings screen and tab with crisp, custom-drawn geometric SVG vector icons
 * matching our Star Citizen Cyan/White OLED Stream Deck keys 1-to-1!
 *
 * FOR FUTURE AIs:
 * - Every icon uses `stroke="currentColor"` / `fill="currentColor"` inside a clean `24x24` viewBox
 *   so button hover states, green `Set` glows, amber warnings, and red alerts tint automatically!
 * - `HUDIcons.hydrate(root)` auto-upgrades `#gear-toggle`, `.icon-picker-btn`, and any element
 *   carrying `data-hud-icon="<name>"` (optional `data-size="<px>"`).
 */
(function (global) {
    const ICONS = {
        gear: `<circle cx="12" cy="12" r="3.2"/><path d="M12 2.5v2.4M12 19.1v2.4M4.9 4.9l1.7 1.7M17.4 17.4l1.7 1.7M2.5 12h2.4M19.1 12h2.4M4.9 19.1l1.7-1.7M17.4 6.6l1.7-1.7"/><circle cx="12" cy="12" r="7" stroke-dasharray="3.2 2.3"/>`,
        img_default: `<rect x="3" y="4" width="18" height="16" rx="2.5"/><circle cx="8.5" cy="9.2" r="1.5" fill="currentColor" stroke="none"/><path d="M4.5 17.5l4.6-4.8 3.1 3.1 2.5-2.6 4.8 4.3"/>`,
        img_pressed: `<rect x="3" y="15.5" width="18" height="4.5" rx="1.5"/><path d="M12 3.5v8.5M8.2 8.8L12 12.6l3.8-3.8"/>`,
        img_toggle: `<path d="M17.5 6.5A7.2 7.2 0 0 0 6.2 7.4M6.5 17.5A7.2 7.2 0 0 0 17.8 16.6"/><path d="M15.2 3.8l2.6 2.8-3.4 1.2M8.8 20.2l-2.6-2.8 3.4-1.2"/>`,
        pin: `<path d="M9 3.5h6l-1.2 5.2 3.2 3v1.8H7v-1.8l3.2-3L9 3.5z"/><path d="M12 13.5v7"/>`,
        unpin: `<path d="M9 3.5h6l-1.2 5.2 3.2 3v1.8H7v-1.8l3.2-3L9 3.5z" opacity="0.5"/><path d="M12 13.5v7M4 4l16 16"/>`,
        trash: `<path d="M4.5 6.5h15M9.5 6.5V4.5a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v2"/><path d="M6.8 6.5l.8 12.5a1.5 1.5 0 0 0 1.5 1.4h5.8a1.5 1.5 0 0 0 1.5-1.4l.8-12.5"/><path d="M10 10.5v6M14 10.5v6"/>`,
        undo: `<path d="M8.5 7.5L4 12l4.5 4.5"/><path d="M4.5 12h9.8a5.2 5.2 0 0 1 0 10.4H11"/>`,
        home: `<path d="M3.5 11.2L12 4l8.5 7.2"/><path d="M6.2 9.2V19.5h4.2v-5h3.2v5h4.2V9.2"/>`,
        folder: `<path d="M3.5 6.5a1.8 1.8 0 0 1 1.8-1.8h4.2l2 2.3h7.2a1.8 1.8 0 0 1 1.8 1.8v8.8a1.8 1.8 0 0 1-1.8 1.8H5.3a1.8 1.8 0 0 1-1.8-1.8z"/>`,
        page: `<path d="M6.5 3.5h7.8l4.2 4.2v12.8a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-16a1 1 0 0 1 1-1z"/><path d="M14 3.5V8h4.5M8.8 12.2h6.4M8.8 15.8h4.4"/>`,
        category_del: `<path d="M3.5 6.5a1.8 1.8 0 0 1 1.8-1.8h4.2l2 2.3h7.2a1.8 1.8 0 0 1 1.8 1.8v8.8a1.8 1.8 0 0 1-1.8 1.8H5.3a1.8 1.8 0 0 1-1.8-1.8z"/><path d="M9.5 11.2l5 5M14.5 11.2l-5 5"/>`,
        refresh: `<path d="M19.5 12a7.5 7.5 0 1 1-2.1-5.2"/><path d="M19.5 4.5v3.8h-3.8"/>`,
        restore: `<path d="M4.5 12a7.5 7.5 0 1 0 2.1-5.2"/><path d="M4.5 4.5v3.8h3.8"/>`,
        check: `<circle cx="12" cy="12" r="8.8"/><path d="M8.2 12.3l2.6 2.6 5.2-5.4"/>`,
        cross: `<circle cx="12" cy="12" r="8.8"/><path d="M9 9l6 6M15 9l-6 6"/>`,
        warn: `<path d="M12 3.8L21 19.5H3L12 3.8z"/><path d="M12 9.5v4.5"/><circle cx="12" cy="16.8" r="1" fill="currentColor" stroke="none"/>`,
        question: `<circle cx="12" cy="12" r="8.8"/><path d="M9.6 9.3a2.5 2.5 0 0 1 4.7 1.1c0 1.6-2.3 2-2.3 3.4"/><circle cx="12" cy="17" r="1" fill="currentColor" stroke="none"/>`,
        copy: `<rect x="8.5" y="8.5" width="11" height="12" rx="1.8"/><path d="M15.5 8.5V5.3a1.8 1.8 0 0 0-1.8-1.8H6.3a1.8 1.8 0 0 0-1.8 1.8v9.4a1.8 1.8 0 0 0 1.8 1.8h2.2"/>`,
        support: `<path d="M12 3.2l7.5 3.1v5.2c0 4.8-3.2 7.8-7.5 9.3-4.3-1.5-7.5-4.5-7.5-9.3V6.3L12 3.2z"/><path d="M12 8.4v6.6M8.7 11.7h6.6"/>`,
        bolt: `<path d="M13.5 2.8L5.5 13h5.6l-1.4 8.2L18.5 11h-5.6l.6-8.2z" fill="currentColor" stroke="none"/>`,
        test: `<circle cx="12" cy="12" r="7.5"/><circle cx="12" cy="12" r="2.2" fill="currentColor" stroke="none"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3"/>`,
        search: `<circle cx="10.5" cy="10.5" r="6.5"/><path d="M15.5 15.5L20.5 20.5"/>`,
        terminal: `<rect x="3" y="4.5" width="18" height="15" rx="2.2"/><path d="M7.2 9.5l3 2.5-3 2.5M12.5 14.8h4.2"/>`,
        chat: `<rect x="3.5" y="4.5" width="17" height="12.5" rx="3"/><path d="M7.5 17l-2.5 3.5 5-3.5"/><circle cx="8.5" cy="10.8" r="1.1" fill="currentColor" stroke="none"/><circle cx="12" cy="10.8" r="1.1" fill="currentColor" stroke="none"/><circle cx="15.5" cy="10.8" r="1.1" fill="currentColor" stroke="none"/>`,
        text: `<path d="M4.5 6.2h15M12 6.2v12.5M8.5 18.7h7"/>`,
        keyboard: `<rect x="2.8" y="6" width="18.4" height="12" rx="2.2"/><path d="M6.2 9.8h1.8M10 9.8h1.8M13.8 9.8h1.8M17.2 9.8h.8M6.2 13.8h1.8M10 13.8h5.5M17.2 13.8h.8"/>`,
        ship: `<path d="M12 3.2l7.5 16.5-7.5-3.8-7.5 3.8L12 3.2z"/>`,
        mouse: `<rect x="6.5" y="3" width="11" height="18" rx="5.5"/><path d="M12 7v4"/>`,
        dial: `<path d="M5.6 18.2a8.5 8.5 0 1 1 12.8 0"/><circle cx="12" cy="12.5" r="4.6"/><path d="M12 12.5l3-3"/>`,
        slow: `<path d="M6 16.5a6.5 6.5 0 1 1 12 0"/><path d="M12 15l-3.6-2.6"/>`,
        fast: `<path d="M5.5 7.5L10.5 12l-5 4.5M12.5 7.5L17.5 12l-5 4.5"/>`,
        speaker: `<path d="M4 9.5h3.5l4.8-4.2v13.4l-4.8-4.2H4z" fill="currentColor"/><path d="M15.6 9a4.5 4.5 0 0 1 0 6M18.4 6.5a8 8 0 0 1 0 11"/>`,
        speaker_low: `<path d="M4 9.5h3.5l4.8-4.2v13.4l-4.8-4.2H4z" fill="currentColor"/><path d="M15.8 9.2a4.2 4.2 0 0 1 0 5.6"/>`,
        speaker_mute: `<path d="M4 9.5h3.5l4.8-4.2v13.4l-4.8-4.2H4z" fill="currentColor"/><path d="M15.5 9l5 6M20.5 9l-5 6"/>`,
        mic: `<rect x="8.8" y="3.5" width="6.4" height="10.2" rx="3.2"/><path d="M5.8 11.2a6.2 6.2 0 0 0 12.4 0M12 17.4v3.2M8.5 20.6h7"/>`,
        music: `<path d="M9.5 17V6.5l9-2V15"/><circle cx="7.2" cy="17.5" r="2.3" fill="currentColor"/><circle cx="16.2" cy="15.5" r="2.3" fill="currentColor"/>`,
        monitor: `<rect x="3" y="4.2" width="18" height="12.2" rx="1.8"/><path d="M12 16.4v3.4M8 19.8h8"/>`,
        window: `<rect x="3" y="4.5" width="18" height="15" rx="2"/><path d="M3 9h18M6.5 6.8h.5M9.5 6.8h.5"/>`,
        hourglass: `<path d="M6.5 3.8h11M6.5 20.2h11M7.8 3.8c0 4.2 4.2 6.2 4.2 8.2s-4.2 4-4.2 8.2M16.2 3.8c0 4.2-4.2 6.2-4.2 8.2s4.2 4 4.2 8.2"/>`,
        sliders: `<path d="M4 7h16M4 12h16M4 17h16"/><circle cx="9" cy="7" r="2" fill="currentColor"/><circle cx="15" cy="12" r="2" fill="currentColor"/><circle cx="11" cy="17" r="2" fill="currentColor"/>`,
        shield: `<path d="M12 3.2l7.5 3.1v5.2c0 4.8-3.2 7.8-7.5 9.3-4.3-1.5-7.5-4.5-7.5-9.3V6.3L12 3.2z"/>`,
        wrench: `<path d="M14.7 6.3a4.2 4.2 0 0 0 3 5.1l-8.4 8.4a1.8 1.8 0 0 1-2.6-2.6l8.4-8.4a4.2 4.2 0 0 0-.4-2.5z"/><path d="M15.5 4.2l4.3 4.3"/>`,
        info: `<circle cx="12" cy="12" r="8.8"/><path d="M12 11v5"/><circle cx="12" cy="8" r="1" fill="currentColor" stroke="none"/>`,
        upload: `<path d="M12 15.5V4.5M7.5 9L12 4.5 16.5 9"/><path d="M4.5 15.5v3a1.5 1.5 0 0 0 1.5 1.5h12a1.5 1.5 0 0 0 1.5-1.5v-3"/>`,
        download: `<path d="M12 4.5v11M7.5 11.5L12 16l4.5-4.5"/><path d="M4.5 15.5v3a1.5 1.5 0 0 0 1.5 1.5h12a1.5 1.5 0 0 0 1.5-1.5v-3"/>`,
        grid: `<rect x="3.5" y="3.5" width="7" height="7" rx="1.4"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.4"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.4"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.4"/>`
    };

    function svg(name, size = 14, extraClass = "") {
        const body = ICONS[name] || ICONS.bolt;
        const cls = extraClass ? `hud-ico ${extraClass}` : "hud-ico";
        return `<svg class="${cls}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
    }

    function hydrate(root = document) {
        if (!root || !root.querySelectorAll) return;

        // 1. Upgrade the main Settings gear button across all 9 PIs
        const gear = root.getElementById ? root.getElementById("gear-toggle") : null;
        if (gear && !gear.querySelector("svg")) {
            gear.innerHTML = svg("gear", 16);
        }

        // 2. Upgrade Default / Pressed / Toggle icon picker buttons across all PIs
        root.querySelectorAll(".icon-picker-btn").forEach((btn) => {
            if (btn.querySelector("svg")) return;
            const oc = btn.getAttribute("onclick") || "";
            if (oc.includes("img_default")) btn.innerHTML = svg("img_default", 14);
            else if (oc.includes("img_pressed")) btn.innerHTML = svg("img_pressed", 14);
            else if (oc.includes("img_toggle")) btn.innerHTML = svg("img_toggle", 14);
        });

        // 3. Upgrade any explicit `[data-hud-icon]` element
        root.querySelectorAll("[data-hud-icon]").forEach((el) => {
            const key = el.getAttribute("data-hud-icon");
            const sz = parseInt(el.getAttribute("data-size"), 10) || 13;
            el.innerHTML = svg(key, sz);
        });
    }

    global.HUDIcons = { svg, hydrate, ICONS };

    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", () => hydrate(document));
    } else {
        hydrate(document);
    }
})(window);
