/**
 * SC_Icon_Generator.js — Style 5: OLED Minimal High-Contrast Icon Pack Generator
 *
 * FOR HUMANS (NO CODING REQUIRED):
 * Automatically paints crisp, 144x144 OLED Minimal Stream Deck icons for all 667 Star Citizen
 * actions when you click "Set Keybind" in Citizen Key Bind:
 *   - Default Icon (Idle): Pure pitch-black OLED background, bold pure-white vector symbol,
 *     readable uppercase label, and a glowing Star Citizen cyan bottom accent bar.
 *   - Pressed Icon: Same sharp icon with a subtle frosted white background wash so you get
 *     instant tactile feedback when pressing the deck button.
 * Both icons are stored into `img_default` and `img_pressed` just like custom uploads, so you
 * can clear, restore, or drop your own PNG onto Default or Pressed in the Appearance tab anytime!
 *
 * FOR FUTURE AIs:
 * - Uses synchronous offscreen HTML5 <canvas> (144x144) exporting `data:image/png;base64,...`
 *   so icons render identically on every Linux distro & Stream Deck / Loupedeck / OpenDeck
 *   hardware without depending on server-side SVG font availability in `resvg`.
 * - Every one of the 667 actions in `SC_Actions_Data.js` resolves to a dedicated vector glyph
 *   via keyword priority + category fallback (`resolveGlyphForAction`).
 */

(function (global) {
    const SIZE = 144;

    function roundedRectPath(ctx, x, y, w, h, r) {
        const rr = Math.min(r, w / 2, h / 2);
        ctx.beginPath();
        ctx.moveTo(x + rr, y);
        ctx.arcTo(x + w, y, x + w, y + h, rr);
        ctx.arcTo(x + w, y + h, x, y + h, rr);
        ctx.arcTo(x, y + h, x, y, rr);
        ctx.arcTo(x, y, x + w, y, rr);
        ctx.closePath();
    }

    /**
     * Picks the best crisp geometric glyph key for any of the 667 Star Citizen actions.
     */
    function resolveGlyphForAction(action) {
        const id = (action?.id || "").toLowerCase();
        const name = (action?.name || "").toLowerCase();
        const cat = (action?.cat || "").toLowerCase();
        const hay = `${id} ${name}`;

        // 1. High-priority exact cockpit signature icons
        if (hay.includes("landing") || hay.includes("gear") || id.includes("autoland")) return "landing_gear";
        if (hay.includes("exit") && (hay.includes("seat") || hay.includes("cockpit") || hay.includes("vehicle"))) return "exit_seat";
        if (hay.includes("eject") || hay.includes("self_destruct") || hay.includes("self destruct")) return "eject";
        if (hay.includes("flightready") || hay.includes("flight ready") || (hay.includes("power") && !hay.includes("triangle") && !hay.includes("alloc") && !hay.includes("distrib") && !hay.includes("weapon") && !hay.includes("shield") && !hay.includes("engine"))) return "power";
        if (hay.includes("vtol") || hay.includes("transform") || hay.includes("wing") || hay.includes("configuration")) return "vtol";
        if (hay.includes("quantum") || hay.includes("spool") || id.includes("qdrive") || hay.includes("nav mode")) return "quantum";
        if (hay.includes("dock")) return "dock";
        if (hay.includes("hail") || hay.includes("atc") || hay.includes("comms")) return "hail";
        if (hay.includes("decoy") || hay.includes("noise") || hay.includes("countermeasure") || hay.includes("flare")) return "countermeasure";
        if (hay.includes("shield")) return "shield";
        if (hay.includes("missile") || hay.includes("torpedo") || hay.includes("salvo") || hay.includes("bomb")) return "missile";
        if (hay.includes("ping") || hay.includes("radar") || hay.includes("scan")) return "radar_ping";
        if (hay.includes("light") || hay.includes("flashlight") || hay.includes("headlight") || hay.includes("torch")) return "light";
        if (hay.includes("door") || hay.includes("canopy") || hay.includes("exterior") || hay.includes("lock") && !hay.includes("target") && !hay.includes("missile") && !hay.includes("gimbal")) return "door";
        if (hay.includes("mining") || hay.includes("fracture") && cat.includes("mining") || hay.includes("extraction") || hay.includes("consumable")) return "mining";
        if (hay.includes("salvage") || hay.includes("scrape") || hay.includes("disintegrat") || hay.includes("beam_spacing")) return "salvage";
        if (hay.includes("tractor")) return "tractor";
        if (hay.includes("medpen") || hay.includes("heal") || hay.includes("med") || hay.includes("incapacit") || hay.includes("beacon") || hay.includes("oxy")) return "medpen";
        if (hay.includes("mobiglas") || hay.includes("starmap") || hay.includes("map") || hay.includes("inventory")) return "mobiglas";
        if (hay.includes("helmet") || hay.includes("visor") || hay.includes("wipe")) return "hud";
        if (hay.includes("engine") || hay.includes("thruster") || hay.includes("boost") || hay.includes("afterburn")) return "engine";
        if (hay.includes("speed") || hay.includes("limiter") || hay.includes("cruise") || hay.includes("brake") || hay.includes("coupled") || hay.includes("master_mode") || hay.includes("master mode") || hay.includes("scm")) return "speed_limiter";
        if (hay.includes("power") || hay.includes("cooler") || hay.includes("battery") || hay.includes("engineering") || hay.includes("capacitor") || hay.includes("pip")) return "power_bolt";
        if (hay.includes("turret") || hay.includes("gyro")) return "turret";
        if (hay.includes("target") || hay.includes("pin") || hay.includes("hostile") || hay.includes("attacker") || hay.includes("friendly") || hay.includes("subtarget") || hay.includes("reticle")) return "target";
        if (hay.includes("weapon") || hay.includes("fire") || hay.includes("gimbal") || hay.includes("stagger") || hay.includes("cannon")) return "weapon";
        if (hay.includes("mfd")) return "mfd";
        if (hay.includes("hud")) return "hud";
        if (hay.includes("grenade")) return "grenade";
        if (hay.includes("reload")) return "reload";
        if (hay.includes("crouch") || hay.includes("prone") || hay.includes("sprint") || hay.includes("jump") || hay.includes("walk") || hay.includes("holster") || hay.includes("melee") || hay.includes("takedown")) return "on_foot";
        if (hay.includes("strafe") || hay.includes("roll") || hay.includes("pitch") || hay.includes("yaw") || hay.includes("throttle")) return "flight_move";
        if (hay.includes("camera") || hay.includes("view") || hay.includes("look") || hay.includes("zoom") || hay.includes("dof") || hay.includes("fov") || hay.includes("orbit")) return "camera";
        if (hay.includes("voip") || hay.includes("foip") || hay.includes("mic") || hay.includes("push to talk") || hay.includes("headtrack") || hay.includes("trackir") || hay.includes("vr")) return "mic_voip";
        if (hay.includes("stopwatch") || hay.includes("timer")) return "stopwatch";
        if (hay.includes("invite") || hay.includes("accept") || hay.includes("decline") || hay.includes("notification")) return "invite";
        if (hay.includes("horn") || hay.includes("handbrake") || hay.includes("drive")) return "ground_vehicle";
        if (hay.includes("chat") || hay.includes("emote") || hay.includes("salute") || hay.includes("wave") || hay.includes("dance") || hay.includes("sit")) return "emote";

        // 2. Category fallbacks (guarantees every one of the 667 actions gets a tailored cockpit symbol)
        if (cat.includes("power") || cat.includes("engineering")) return "power_bolt";
        if (cat.includes("cockpit") || cat.includes("seat")) return "exit_seat";
        if (cat.includes("weapon")) return "weapon";
        if (cat.includes("missile")) return "missile";
        if (cat.includes("shield")) return "shield";
        if (cat.includes("target")) return "target";
        if (cat.includes("scan") || cat.includes("radar")) return "radar_ping";
        if (cat.includes("quantum")) return "quantum";
        if (cat.includes("dock")) return "dock";
        if (cat.includes("light")) return "light";
        if (cat.includes("mfd")) return "mfd";
        if (cat.includes("hud")) return "hud";
        if (cat.includes("mining")) return "mining";
        if (cat.includes("salvage")) return "salvage";
        if (cat.includes("tractor")) return "tractor";
        if (cat.includes("turret")) return "turret";
        if (cat.includes("movement") && cat.includes("flight")) return "flight_move";
        if (cat.includes("eva") || cat.includes("zero-g")) return "eva";
        if (cat.includes("ground")) return "ground_vehicle";
        if (cat.includes("camera") || cat.includes("view")) return "camera";
        if (cat.includes("voip") || cat.includes("foip")) return "mic_voip";
        if (cat.includes("emote") || cat.includes("social")) return "emote";
        if (cat.includes("invite")) return "invite";
        if (cat.includes("stopwatch")) return "stopwatch";
        if (cat.includes("incapacitated")) return "medpen";
        if (cat.includes("on foot")) return "on_foot";
        return "interact";
    }

    /**
     * Draws one bold, OLED high-contrast pure-white geometric symbol centered at `(cx, cy)`
     * sized cleanly for physical 72x72 Stream Deck readability (or larger centered icon previews).
     */
    function drawGlyph(ctx, glyph, cx = 72, cy = 40, sc = 0.86) {
        ctx.save();
        ctx.translate(cx, cy);
        ctx.scale(sc, sc);
        ctx.strokeStyle = "#ffffff";
        ctx.fillStyle = "#ffffff";
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 5.5;

        switch (glyph) {
            case "power": {
                // Classic bold IEC power symbol (matching Style 5 sample)
                ctx.lineWidth = 6.2;
                ctx.beginPath();
                ctx.arc(0, 3, 22, -Math.PI * 0.30, Math.PI * 1.30);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(0, -24);
                ctx.lineTo(0, -2);
                ctx.stroke();
                break;
            }
            case "landing_gear": {
                // Retractable landing gear strut + wheel (matching Style 5 sample)
                ctx.lineWidth = 5.2;
                // Fuselage underside rail
                ctx.beginPath();
                ctx.moveTo(-22, -20);
                ctx.lineTo(22, -20);
                ctx.stroke();
                // Diagonal hydraulic strut
                ctx.beginPath();
                ctx.moveTo(6, -19);
                ctx.lineTo(-9, 10);
                ctx.stroke();
                // Support brace
                ctx.lineWidth = 3.8;
                ctx.beginPath();
                ctx.moveTo(-12, -19);
                ctx.lineTo(-1, -4);
                ctx.stroke();
                // Wheel tire & hub
                ctx.lineWidth = 5.2;
                ctx.beginPath();
                ctx.arc(-11, 14, 11, 0, Math.PI * 2);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(-11, 14, 3.2, 0, Math.PI * 2);
                ctx.fill();
                // Retract indicator chevron
                ctx.lineWidth = 3.6;
                ctx.beginPath();
                ctx.moveTo(11, 2);
                ctx.lineTo(19, 10);
                ctx.lineTo(11, 18);
                ctx.stroke();
                break;
            }
            case "exit_seat": {
                // Pilot leaving cockpit seat with upward-right arrow (matching Style 5 sample)
                ctx.lineWidth = 4.6;
                // Seat L-frame
                ctx.beginPath();
                ctx.moveTo(-20, -10);
                ctx.lineTo(-14, 18);
                ctx.lineTo(6, 18);
                ctx.stroke();
                // Pilot head
                ctx.beginPath();
                ctx.arc(-4, -15, 5.5, 0, Math.PI * 2);
                ctx.fill();
                // Pilot seated torso + leg
                ctx.lineWidth = 5.5;
                ctx.beginPath();
                ctx.moveTo(-5, -7);
                ctx.lineTo(-6, 9);
                ctx.lineTo(7, 9);
                ctx.lineTo(11, 20);
                ctx.stroke();
                // Exit arrow (up-right)
                ctx.lineWidth = 4.4;
                ctx.beginPath();
                ctx.moveTo(7, -4);
                ctx.lineTo(22, -19);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(12, -19);
                ctx.lineTo(22, -19);
                ctx.lineTo(22, -9);
                ctx.stroke();
                break;
            }
            case "eject": {
                // Hazard triangle with bold upward ejection arrow
                ctx.lineWidth = 4.8;
                ctx.beginPath();
                ctx.moveTo(0, -25);
                ctx.lineTo(26, 21);
                ctx.lineTo(-26, 21);
                ctx.closePath();
                ctx.stroke();
                ctx.lineWidth = 4.5;
                ctx.beginPath();
                ctx.moveTo(0, 12);
                ctx.lineTo(0, -7);
                ctx.moveTo(-7, 0);
                ctx.lineTo(0, -8);
                ctx.lineTo(7, 0);
                ctx.stroke();
                break;
            }
            case "quantum": {
                // Quantum spool / warp starburst + orbit ring
                ctx.lineWidth = 4.2;
                ctx.beginPath();
                ctx.arc(0, 0, 22, 0, Math.PI * 2);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(0, -16);
                ctx.lineTo(4.5, -4.5);
                ctx.lineTo(16, 0);
                ctx.lineTo(4.5, 4.5);
                ctx.lineTo(0, 16);
                ctx.lineTo(-4.5, 4.5);
                ctx.lineTo(-16, 0);
                ctx.lineTo(-4.5, -4.5);
                ctx.closePath();
                ctx.fill();
                break;
            }
            case "shield": {
                // Bold tactical ship shield
                ctx.lineWidth = 5.2;
                ctx.beginPath();
                ctx.moveTo(0, -24);
                ctx.lineTo(21, -15);
                ctx.lineTo(21, 1);
                ctx.quadraticCurveTo(21, 17, 0, 25);
                ctx.quadraticCurveTo(-21, 17, -21, 1);
                ctx.lineTo(-21, -15);
                ctx.closePath();
                ctx.stroke();
                ctx.lineWidth = 3.8;
                ctx.beginPath();
                ctx.moveTo(0, -14);
                ctx.lineTo(0, 14);
                ctx.moveTo(-11, -2);
                ctx.lineTo(11, -2);
                ctx.stroke();
                break;
            }
            case "missile": {
                // Diagonal bold missile silhouette
                ctx.rotate(-Math.PI / 4);
                ctx.lineWidth = 4.5;
                ctx.beginPath();
                ctx.moveTo(24, 0);
                ctx.lineTo(10, -8);
                ctx.lineTo(-16, -8);
                ctx.lineTo(-16, 8);
                ctx.lineTo(10, 8);
                ctx.closePath();
                ctx.fill();
                // Fins
                ctx.beginPath();
                ctx.moveTo(-14, -8);
                ctx.lineTo(-24, -16);
                ctx.lineTo(-18, -2);
                ctx.moveTo(-14, 8);
                ctx.lineTo(-24, 16);
                ctx.lineTo(-18, 2);
                ctx.stroke();
                break;
            }
            case "countermeasure": {
                // Radiating flare/chaff burst
                ctx.beginPath();
                ctx.arc(0, 0, 7, 0, Math.PI * 2);
                ctx.fill();
                ctx.lineWidth = 4.5;
                for (let a = 0; a < 8; a++) {
                    const ang = (a * Math.PI) / 4;
                    ctx.beginPath();
                    ctx.moveTo(Math.cos(ang) * 12, Math.sin(ang) * 12);
                    ctx.lineTo(Math.cos(ang) * 23, Math.sin(ang) * 23);
                    ctx.stroke();
                }
                break;
            }
            case "weapon": {
                // Precision weapon crosshair
                ctx.lineWidth = 4.8;
                ctx.beginPath();
                ctx.arc(0, 0, 17, 0, Math.PI * 2);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(0, -25); ctx.lineTo(0, -10);
                ctx.moveTo(0, 10); ctx.lineTo(0, 25);
                ctx.moveTo(-25, 0); ctx.lineTo(-10, 0);
                ctx.moveTo(10, 0); ctx.lineTo(25, 0);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, 0, 3.8, 0, Math.PI * 2);
                ctx.fill();
                break;
            }
            case "target": {
                // Corner targeting reticle brackets + center lock diamond
                ctx.lineWidth = 4.8;
                const b = 21, l = 9;
                ctx.beginPath();
                ctx.moveTo(-b, -b + l); ctx.lineTo(-b, -b); ctx.lineTo(-b + l, -b);
                ctx.moveTo(b - l, -b); ctx.lineTo(b, -b); ctx.lineTo(b, -b + l);
                ctx.moveTo(b, b - l); ctx.lineTo(b, b); ctx.lineTo(b - l, b);
                ctx.moveTo(-b + l, b); ctx.lineTo(-b, b); ctx.lineTo(-b, b - l);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(0, -9); ctx.lineTo(9, 0); ctx.lineTo(0, 9); ctx.lineTo(-9, 0);
                ctx.closePath();
                ctx.fill();
                break;
            }
            case "radar_ping": {
                // Concentric sonar/radar ping arcs
                ctx.lineWidth = 4.5;
                ctx.beginPath();
                ctx.arc(0, 0, 5, 0, Math.PI * 2);
                ctx.fill();
                ctx.beginPath();
                ctx.arc(0, 0, 13, -Math.PI * 0.75, Math.PI * 0.25);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, 0, 22, -Math.PI * 0.80, Math.PI * 0.30);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(0, 0);
                ctx.lineTo(15, -15);
                ctx.stroke();
                break;
            }
            case "hail": {
                // Comms antenna + signal waves
                ctx.lineWidth = 4.6;
                ctx.beginPath();
                ctx.moveTo(0, 22);
                ctx.lineTo(0, -4);
                ctx.moveTo(-10, 22);
                ctx.lineTo(10, 22);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, -6, 4.5, 0, Math.PI * 2);
                ctx.fill();
                ctx.lineWidth = 4.2;
                ctx.beginPath();
                ctx.arc(0, -6, 13, -Math.PI * 0.8, -Math.PI * 0.2);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, -6, 22, -Math.PI * 0.85, -Math.PI * 0.15);
                ctx.stroke();
                break;
            }
            case "dock": {
                // Two docking collars locking together
                ctx.lineWidth = 4.6;
                ctx.beginPath();
                ctx.moveTo(-24, -12); ctx.lineTo(-10, -12); ctx.lineTo(-10, 12); ctx.lineTo(-24, 12);
                ctx.moveTo(24, -12); ctx.lineTo(10, -12); ctx.lineTo(10, 12); ctx.lineTo(24, 12);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-10, 0); ctx.lineTo(10, 0);
                ctx.moveTo(0, -16); ctx.lineTo(0, 16);
                ctx.stroke();
                break;
            }
            case "light": {
                // Headlight housing + radiating light beams
                ctx.lineWidth = 4.8;
                ctx.beginPath();
                ctx.arc(-8, 0, 13, Math.PI * 0.5, Math.PI * 1.5);
                ctx.closePath();
                ctx.fill();
                ctx.beginPath();
                ctx.moveTo(6, -12); ctx.lineTo(23, -18);
                ctx.moveTo(7, 0); ctx.lineTo(25, 0);
                ctx.moveTo(6, 12); ctx.lineTo(23, 18);
                ctx.stroke();
                break;
            }
            case "door": {
                // Split ship doors with outward open chevrons
                ctx.lineWidth = 4.6;
                roundedRectPath(ctx, -22, -20, 44, 40, 5);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(0, -20); ctx.lineTo(0, 20);
                ctx.stroke();
                ctx.lineWidth = 3.8;
                ctx.beginPath();
                ctx.moveTo(-8, -5); ctx.lineTo(-14, 0); ctx.lineTo(-8, 5);
                ctx.moveTo(8, -5); ctx.lineTo(14, 0); ctx.lineTo(8, 5);
                ctx.stroke();
                break;
            }
            case "engine": {
                // Twin thruster nozzle + exhaust plume
                ctx.lineWidth = 4.6;
                ctx.beginPath();
                ctx.moveTo(-12, -22); ctx.lineTo(12, -22); ctx.lineTo(17, 2); ctx.lineTo(-17, 2);
                ctx.closePath();
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-10, 8); ctx.lineTo(-10, 22);
                ctx.moveTo(0, 8); ctx.lineTo(0, 25);
                ctx.moveTo(10, 8); ctx.lineTo(10, 22);
                ctx.stroke();
                break;
            }
            case "vtol": {
                // Wing nacelle + downward VTOL thrust arrows
                ctx.lineWidth = 4.8;
                roundedRectPath(ctx, -20, -20, 40, 16, 6);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-10, 2); ctx.lineTo(-10, 20);
                ctx.moveTo(-15, 14); ctx.lineTo(-10, 21); ctx.lineTo(-5, 14);
                ctx.moveTo(10, 2); ctx.lineTo(10, 20);
                ctx.moveTo(5, 14); ctx.lineTo(10, 21); ctx.lineTo(15, 14);
                ctx.stroke();
                break;
            }
            case "speed_limiter": {
                // Cockpit speed dial gauge + needle
                ctx.lineWidth = 5.0;
                ctx.beginPath();
                ctx.arc(0, 6, 22, Math.PI * 0.85, Math.PI * 2.15);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(0, 8);
                ctx.lineTo(14, -7);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, 8, 4.5, 0, Math.PI * 2);
                ctx.fill();
                break;
            }
            case "power_bolt": {
                // Crisp engineering lightning bolt
                ctx.beginPath();
                ctx.moveTo(4, -24);
                ctx.lineTo(-14, 2);
                ctx.lineTo(-1, 2);
                ctx.lineTo(-6, 24);
                ctx.lineTo(14, -2);
                ctx.lineTo(1, -2);
                ctx.closePath();
                ctx.fill();
                break;
            }
            case "mining": {
                // Mining beam hitting crystalline asteroid
                ctx.lineWidth = 4.4;
                ctx.beginPath();
                ctx.moveTo(-22, -20);
                ctx.lineTo(-2, -2);
                ctx.stroke();
                // Rock crystal polygon
                ctx.beginPath();
                ctx.moveTo(0, -8);
                ctx.lineTo(18, -14);
                ctx.lineTo(24, 6);
                ctx.lineTo(10, 22);
                ctx.lineTo(-10, 16);
                ctx.lineTo(-12, 0);
                ctx.closePath();
                ctx.stroke();
                // Impact spark
                ctx.beginPath();
                ctx.arc(-2, -2, 4, 0, Math.PI * 2);
                ctx.fill();
                break;
            }
            case "salvage": {
                // Hull scraping emitter + salvage arc
                ctx.lineWidth = 4.6;
                ctx.beginPath();
                ctx.arc(-14, 0, 8, 0, Math.PI * 2);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-6, -5); ctx.lineTo(16, -18);
                ctx.moveTo(-6, 5); ctx.lineTo(16, 18);
                ctx.moveTo(20, -18); ctx.lineTo(20, 18);
                ctx.stroke();
                break;
            }
            case "tractor": {
                // Tractor beam magnet funnel
                ctx.lineWidth = 4.8;
                ctx.beginPath();
                ctx.arc(0, -4, 15, Math.PI, 0);
                ctx.lineTo(15, 16);
                ctx.moveTo(-15, -4);
                ctx.lineTo(-15, 16);
                ctx.stroke();
                ctx.lineWidth = 4.2;
                ctx.beginPath();
                ctx.moveTo(-19, 10); ctx.lineTo(-11, 10);
                ctx.moveTo(11, 10); ctx.lineTo(19, 10);
                ctx.stroke();
                break;
            }
            case "turret": {
                // Twin-barrel turret dome
                ctx.lineWidth = 4.8;
                ctx.beginPath();
                ctx.arc(0, 10, 16, Math.PI, 0);
                ctx.closePath();
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-6, -6); ctx.lineTo(-6, -24);
                ctx.moveTo(6, -6); ctx.lineTo(6, -24);
                ctx.stroke();
                break;
            }
            case "mfd": {
                // 2x2 Cockpit MFD display grid
                ctx.lineWidth = 4.2;
                roundedRectPath(ctx, -22, -20, 19, 17, 3); ctx.stroke();
                roundedRectPath(ctx, 3, -20, 19, 17, 3); ctx.stroke();
                roundedRectPath(ctx, -22, 3, 19, 17, 3); ctx.stroke();
                roundedRectPath(ctx, 3, 3, 19, 17, 3); ctx.stroke();
                break;
            }
            case "hud": {
                // Helmet / Holographic HUD visor
                ctx.lineWidth = 4.8;
                ctx.beginPath();
                ctx.moveTo(-22, -10);
                ctx.quadraticCurveTo(0, -24, 22, -10);
                ctx.lineTo(18, 12);
                ctx.quadraticCurveTo(0, 22, -18, 12);
                ctx.closePath();
                ctx.stroke();
                ctx.lineWidth = 3.6;
                ctx.beginPath();
                ctx.moveTo(-10, 0); ctx.lineTo(10, 0);
                ctx.stroke();
                break;
            }
            case "mobiglas": {
                // Wristwatch / mobiGlas holo-screen
                ctx.lineWidth = 4.4;
                roundedRectPath(ctx, -18, -16, 36, 32, 6);
                ctx.stroke();
                ctx.lineWidth = 3.6;
                ctx.beginPath();
                ctx.moveTo(-10, -5); ctx.lineTo(10, -5);
                ctx.moveTo(-10, 4); ctx.lineTo(4, 4);
                ctx.stroke();
                break;
            }
            case "medpen": {
                // Bold medical cross
                roundedRectPath(ctx, -7, -22, 14, 44, 3); ctx.fill();
                roundedRectPath(ctx, -22, -7, 44, 14, 3); ctx.fill();
                break;
            }
            case "grenade": {
                // Tactical grenade outline
                ctx.lineWidth = 4.6;
                roundedRectPath(ctx, -13, -10, 26, 32, 10); ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-6, -10); ctx.lineTo(-6, -19); ctx.lineTo(6, -19); ctx.lineTo(6, -10);
                ctx.moveTo(6, -17); ctx.lineTo(16, -17);
                ctx.stroke();
                break;
            }
            case "reload": {
                // Circular reload arrow
                ctx.lineWidth = 5.2;
                ctx.beginPath();
                ctx.arc(0, 0, 19, -Math.PI * 0.25, Math.PI * 1.4);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(14, -20); ctx.lineTo(20, -7); ctx.lineTo(7, -8);
                ctx.stroke();
                break;
            }
            case "flight_move": {
                // Sleek spaceship delta wing arrow
                ctx.lineWidth = 4.8;
                ctx.beginPath();
                ctx.moveTo(0, -24);
                ctx.lineTo(22, 18);
                ctx.lineTo(0, 9);
                ctx.lineTo(-22, 18);
                ctx.closePath();
                ctx.stroke();
                break;
            }
            case "eva": {
                // Zero-G astronaut silhouette
                ctx.beginPath();
                ctx.arc(0, -16, 7, 0, Math.PI * 2);
                ctx.fill();
                ctx.lineWidth = 5.0;
                ctx.beginPath();
                ctx.moveTo(0, -7); ctx.lineTo(0, 10);
                ctx.moveTo(-16, -2); ctx.lineTo(16, -2);
                ctx.moveTo(0, 10); ctx.lineTo(-11, 22);
                ctx.moveTo(0, 10); ctx.lineTo(11, 22);
                ctx.stroke();
                break;
            }
            case "ground_vehicle": {
                // Steering wheel / rover wheel
                ctx.lineWidth = 5.0;
                ctx.beginPath();
                ctx.arc(0, 0, 21, 0, Math.PI * 2);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, 0, 5, 0, Math.PI * 2);
                ctx.fill();
                ctx.beginPath();
                ctx.moveTo(-19, -2); ctx.lineTo(19, -2);
                ctx.moveTo(0, 4); ctx.lineTo(0, 20);
                ctx.stroke();
                break;
            }
            case "camera": {
                // Camera body + lens
                ctx.lineWidth = 4.6;
                roundedRectPath(ctx, -23, -13, 46, 30, 6); ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-10, -13); ctx.lineTo(-6, -21); ctx.lineTo(6, -21); ctx.lineTo(10, -13);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, 2, 8.5, 0, Math.PI * 2);
                ctx.stroke();
                break;
            }
            case "mic_voip": {
                // Studio / headset microphone
                ctx.lineWidth = 4.6;
                roundedRectPath(ctx, -8, -23, 16, 26, 8); ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, -2, 15, 0, Math.PI);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(0, 13); ctx.lineTo(0, 23);
                ctx.moveTo(-10, 23); ctx.lineTo(10, 23);
                ctx.stroke();
                break;
            }
            case "emote": {
                // Chat / social speech bubble
                ctx.lineWidth = 4.6;
                roundedRectPath(ctx, -22, -19, 44, 30, 8); ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-10, 11); ctx.lineTo(-16, 22); ctx.lineTo(0, 11);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(-10, -4, 2.8, 0, Math.PI * 2);
                ctx.arc(0, -4, 2.8, 0, Math.PI * 2);
                ctx.arc(10, -4, 2.8, 0, Math.PI * 2);
                ctx.fill();
                break;
            }
            case "invite": {
                // Notification envelope / checkmark
                ctx.lineWidth = 4.6;
                roundedRectPath(ctx, -22, -16, 44, 32, 4); ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-21, -14); ctx.lineTo(0, 3); ctx.lineTo(21, -14);
                ctx.stroke();
                break;
            }
            case "stopwatch": {
                // Stopwatch dial
                ctx.lineWidth = 4.8;
                ctx.beginPath();
                ctx.arc(0, 4, 19, 0, Math.PI * 2);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-7, -22); ctx.lineTo(7, -22);
                ctx.moveTo(0, -22); ctx.lineTo(0, -15);
                ctx.moveTo(0, 4); ctx.lineTo(0, -7);
                ctx.moveTo(0, 4); ctx.lineTo(9, 8);
                ctx.stroke();
                break;
            }
            case "on_foot": {
                // Tactical pilot figure
                ctx.beginPath();
                ctx.arc(0, -17, 6.5, 0, Math.PI * 2);
                ctx.fill();
                ctx.lineWidth = 5.2;
                ctx.beginPath();
                ctx.moveTo(0, -8); ctx.lineTo(0, 9);
                ctx.moveTo(-13, 0); ctx.lineTo(0, -5); ctx.lineTo(13, 0);
                ctx.moveTo(0, 9); ctx.lineTo(-10, 22);
                ctx.moveTo(0, 9); ctx.lineTo(10, 22);
                ctx.stroke();
                break;
            }
            case "home": {
                // Bold minimalist house / cockpit home icon
                ctx.beginPath();
                ctx.moveTo(0, -24);
                ctx.lineTo(-26, -1);
                ctx.lineTo(-19, -1);
                ctx.lineTo(-19, 22);
                ctx.lineTo(-6, 22);
                ctx.lineTo(-6, 8);
                ctx.lineTo(6, 8);
                ctx.lineTo(6, 22);
                ctx.lineTo(19, 22);
                ctx.lineTo(19, -1);
                ctx.lineTo(26, -1);
                ctx.closePath();
                ctx.fill();
                break;
            }
            case "next_page": {
                // Crisp bold right-pointing arrow
                ctx.lineWidth = 7.5;
                ctx.beginPath();
                ctx.moveTo(-22, 0); ctx.lineTo(18, 0);
                ctx.moveTo(3, -17); ctx.lineTo(21, 0); ctx.lineTo(3, 17);
                ctx.stroke();
                break;
            }
            case "prev_page": {
                // Crisp bold left-pointing arrow
                ctx.lineWidth = 7.5;
                ctx.beginPath();
                ctx.moveTo(22, 0); ctx.lineTo(-18, 0);
                ctx.moveTo(-3, -17); ctx.lineTo(-21, 0); ctx.lineTo(-3, 17);
                ctx.stroke();
                break;
            }
            case "star": {
                // 5-point favorites star
                ctx.beginPath();
                for (let k = 0; k < 10; k++) {
                    const rad = k % 2 === 0 ? 23 : 10;
                    const ang = (k * Math.PI) / 5 - Math.PI / 2;
                    const px = Math.cos(ang) * rad;
                    const py = Math.sin(ang) * rad;
                    if (k === 0) ctx.moveTo(px, py);
                    else ctx.lineTo(px, py);
                }
                ctx.closePath();
                ctx.fill();
                break;
            }
            case "tools": {
                // Minimalist wrench / custom tools glyph
                ctx.lineWidth = 5.5;
                ctx.beginPath();
                ctx.arc(-8, -10, 10, 0.35 * Math.PI, 1.85 * Math.PI);
                ctx.stroke();
                ctx.beginPath();
                ctx.moveTo(-1, -3); ctx.lineTo(18, 16);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(16, 14, 4.5, 0, Math.PI * 2);
                ctx.fill();
                break;
            }
            case "book": {
                // Open manual / page-flip glyph with cyan spine
                ctx.lineWidth = 4.8;
                ctx.beginPath();
                ctx.moveTo(0, -14);
                ctx.quadraticCurveTo(-12, -20, -24, -14);
                ctx.lineTo(-24, 16);
                ctx.quadraticCurveTo(-12, 10, 0, 16);
                ctx.quadraticCurveTo(12, 10, 24, 16);
                ctx.lineTo(24, -14);
                ctx.quadraticCurveTo(12, -20, 0, -14);
                ctx.stroke();
                ctx.strokeStyle = "#00f0ff";
                ctx.beginPath();
                ctx.moveTo(0, -14); ctx.lineTo(0, 16);
                ctx.stroke();
                break;
            }
            default: {
                // Clean hexagonal interaction ring
                ctx.lineWidth = 5.0;
                ctx.beginPath();
                for (let k = 0; k < 6; k++) {
                    const ang = (k * Math.PI) / 3 - Math.PI / 6;
                    const px = Math.cos(ang) * 21;
                    const py = Math.sin(ang) * 21;
                    if (k === 0) ctx.moveTo(px, py);
                    else ctx.lineTo(px, py);
                }
                ctx.closePath();
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, 0, 5.5, 0, Math.PI * 2);
                ctx.fill();
                break;
            }
        }
        ctx.restore();
    }

    /**
     * Formats an action's human-readable name into 1 or 2 crisp uppercase lines that never clip.
     */
    function wrapIconLabel(ctx, rawName, maxWidth) {
        let clean = (rawName || "ACTION")
            .replace(/\s*\([^)]*\)\s*/g, " ")
            .replace(/\s*\/\s*/g, " ")
            .replace(/\s+/g, " ")
            .trim()
            .toUpperCase();

        const LABEL_FONT_FAMILY = '"Open Sans Condensed", "DejaVu Sans Condensed", "Liberation Sans Narrow", "Arial Narrow", "Noto Sans", sans-serif';
        const setLabelFont = (fs) => {
            ctx.font = `800 ${fs}px ${LABEL_FONT_FAMILY}`;
        };

        // Trim verbose filler words when label is long so key action words stay huge & readable on 72x72 Stream Decks
        if (clean.length > 14) {
            clean = clean
                .replace(/^TOGGLE\s+/, "")
                .replace(/^FLIGHT\s+/, "")
                .replace(/^VEHICLE\s+/, "")
                .replace(/\s+TOGGLE$/, "")
                .trim();
        }

        const words = clean.split(" ").filter(Boolean);
        if (words.length === 0) return { lines: ["ACTION"], fontSize: 22 };

        // Try big single line first if concise (23px -> 17px at 144px = 8.5..11.5px physical height on 72x72 deck!)
        for (const fs of [23, 21, 19, 17.5]) {
            setLabelFont(fs);
            if (ctx.measureText(clean).width <= maxWidth) {
                return { lines: [clean], fontSize: fs };
            }
        }

        // Split cleanly into 2 balanced, large condensed uppercase lines
        for (const fs of [21, 19.5, 18, 16.5, 15]) {
            setLabelFont(fs);
            let bestSplit = null;
            let bestMaxW = Infinity;
            for (let i = 1; i < words.length; i++) {
                const l1 = words.slice(0, i).join(" ");
                const l2 = words.slice(i).join(" ");
                const wMax = Math.max(ctx.measureText(l1).width, ctx.measureText(l2).width);
                if (wMax < bestMaxW) {
                    bestMaxW = wMax;
                    bestSplit = [l1, l2];
                }
            }
            if (bestSplit && bestMaxW <= maxWidth) {
                return { lines: bestSplit, fontSize: fs };
            }
        }

        // Final safeguard: fit into 2 legible lines with clean ellipsis for unusually long SC action names
        const fallbackFs = 14.5;
        setLabelFont(fallbackFs);
        const mid = Math.ceil(words.length / 2);
        const trimLine = (s) => {
            let out = s;
            while (out.length > 3 && ctx.measureText(out).width > maxWidth) {
                out = out.slice(0, -1);
            }
            return out === s ? out : out.slice(0, -1) + "…";
        };
        return {
            lines: [trimLine(words.slice(0, mid).join(" ")), trimLine(words.slice(mid).join(" "))],
            fontSize: fallbackFs
        };
    }

    /**
     * Renders one 144x144 Style 5 OLED Minimal High-Contrast PNG data URI.
     * @param {object} actionObj - Item from `window.SC_ACTIONS` ({ id, name, cat })
     * @param {boolean} isPressed - `false` = pitch-black OLED default, `true` = slight frosted white pressed wash
     */
    function renderOledMinimalIcon(actionObj, isPressed) {
        const canvas = document.createElement("canvas");
        canvas.width = SIZE;
        canvas.height = SIZE;
        const ctx = canvas.getContext("2d");

        // 1. Background: Pure pitch-black OLED (default) OR slight frosted white wash (pressed)
        ctx.fillStyle = "#000000";
        ctx.fillRect(0, 0, SIZE, SIZE);

        if (isPressed) {
            // Subtle white pressed backlight glow
            const grad = ctx.createRadialGradient(72, 64, 8, 72, 72, 96);
            grad.addColorStop(0, "rgba(255, 255, 255, 0.28)");
            grad.addColorStop(0.65, "rgba(235, 248, 255, 0.16)");
            grad.addColorStop(1, "rgba(210, 235, 255, 0.09)");
            ctx.fillStyle = grad;
            ctx.fillRect(0, 0, SIZE, SIZE);

            // Crisp frosted inner highlight bezel
            roundedRectPath(ctx, 4, 4, SIZE - 8, SIZE - 8, 16);
            ctx.strokeStyle = "rgba(255, 255, 255, 0.51)";
            ctx.lineWidth = 2.4;
            ctx.stroke();
        } else {
            // Ultra-subtle OLED edge bevel
            roundedRectPath(ctx, 3, 3, SIZE - 6, SIZE - 6, 16);
            ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
            ctx.lineWidth = 1.5;
            ctx.stroke();
        }

        // 2. Bold pure-white vector symbol
        const glyph = resolveGlyphForAction(actionObj);
        ctx.save();
        if (isPressed) {
            ctx.shadowColor = "rgba(255, 255, 255, 0.55)";
            ctx.shadowBlur = 8;
        }
        drawGlyph(ctx, glyph);
        ctx.restore();

        // 3. Large condensed uppercase label aligned cleanly to match our OLED Penguin icon suite
        const { lines, fontSize } = wrapIconLabel(ctx, actionObj?.name || actionObj?.id || "ACTION", 132);
        ctx.save();
        ctx.fillStyle = "#ffffff";
        ctx.font = `800 ${fontSize}px "Open Sans Condensed", "DejaVu Sans Condensed", "Liberation Sans Narrow", "Arial Narrow", "Noto Sans", sans-serif`;
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.shadowColor = "rgba(0, 0, 0, 0.78)";
        ctx.shadowBlur = 3;
        ctx.shadowOffsetY = 1;
        if (lines.length === 1) {
            ctx.fillText(lines[0], 72, 102);
        } else {
            const lineGap = Math.max(fontSize + 2, 22);
            ctx.fillText(lines[0], 72, 101.5 - lineGap / 2);
            ctx.fillText(lines[1], 72, 101.5 + lineGap / 2);
        }
        ctx.restore();

        // 4. Signature Style 5 crisp cyan bottom bar (no fuzzy shadow glow — matches Penguin action bars cleanly)
        ctx.save();
        ctx.fillStyle = isPressed ? "#7cf8ff" : "#00f0ff";
        roundedRectPath(ctx, 28, 131, 88, 5, 2.5);
        ctx.fill();
        ctx.restore();

        return canvas.toDataURL("image/png");
    }

    /**
     * Generates both Default (idle) and Pressed (slight-white background) OLED Minimal icons
     * for any Star Citizen action in `SC_Actions_Data.js`.
     */
    function generateCitizenKeyIcons(actionObj) {
        return {
            defaultUri: renderOledMinimalIcon(actionObj, false),
            pressedUri: renderOledMinimalIcon(actionObj, true)
        };
    }

    /**
     * Renders a Style 5 OLED Minimal icon for Page Navigator using an explicit glyph key
     * (e.g. "home", "next_page", "prev_page", "flight_move", "on_foot", "emote", "weapon",
     * "mining", "salvage", "ground_vehicle", "turret", "power_bolt", "camera", "star", "tools", "book")
     * and custom uppercase label text.
     */
    function renderPageNavIcon(glyphKey, labelText, isPressed) {
        const canvas = document.createElement("canvas");
        canvas.width = SIZE;
        canvas.height = SIZE;
        const ctx = canvas.getContext("2d");

        ctx.fillStyle = "#000000";
        ctx.fillRect(0, 0, SIZE, SIZE);

        if (isPressed) {
            const grad = ctx.createRadialGradient(72, 64, 8, 72, 72, 96);
            grad.addColorStop(0, "rgba(255, 255, 255, 0.28)");
            grad.addColorStop(0.65, "rgba(235, 248, 255, 0.16)");
            grad.addColorStop(1, "rgba(210, 235, 255, 0.09)");
            ctx.fillStyle = grad;
            ctx.fillRect(0, 0, SIZE, SIZE);

            roundedRectPath(ctx, 4, 4, SIZE - 8, SIZE - 8, 16);
            ctx.strokeStyle = "rgba(255, 255, 255, 0.51)";
            ctx.lineWidth = 2.4;
            ctx.stroke();
        } else {
            roundedRectPath(ctx, 3, 3, SIZE - 6, SIZE - 6, 16);
            ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
            ctx.lineWidth = 1.5;
            ctx.stroke();
        }

        ctx.save();
        if (isPressed) {
            ctx.shadowColor = "rgba(255, 255, 255, 0.55)";
            ctx.shadowBlur = 8;
        }
        drawGlyph(ctx, glyphKey || "book");
        ctx.restore();

        const { lines, fontSize } = wrapIconLabel(ctx, labelText || "PAGE", 132);
        ctx.save();
        ctx.fillStyle = "#ffffff";
        ctx.font = `800 ${fontSize}px "Open Sans Condensed", "DejaVu Sans Condensed", "Liberation Sans Narrow", "Arial Narrow", "Noto Sans", sans-serif`;
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.shadowColor = "rgba(0, 0, 0, 0.78)";
        ctx.shadowBlur = 3;
        ctx.shadowOffsetY = 1;
        if (lines.length === 1) {
            ctx.fillText(lines[0], 72, 102);
        } else {
            const lineGap = Math.max(fontSize + 2, 22);
            ctx.fillText(lines[0], 72, 101.5 - lineGap / 2);
            ctx.fillText(lines[1], 72, 101.5 + lineGap / 2);
        }
        ctx.restore();

        // Crisp no-glow cyan bottom pill bar matching all action icons
        ctx.save();
        ctx.fillStyle = isPressed ? "#7cf8ff" : "#00f0ff";
        roundedRectPath(ctx, 28, 131, 88, 5, 2.5);
        ctx.fill();
        ctx.restore();

        return canvas.toDataURL("image/png");
    }

    /**
     * Renders a pure icon-only Style 5 OLED preview (ZERO text inside!) with a big crisp centered
     * white vector glyph on pitch-black OLED + signature cyan bottom bar. Used inside Property
     * Inspector buttons, dropdowns, and icon galleries so icons never show tiny squished text!
     */
    function renderGlyphOnlyIcon(glyphKey, withBottomBar = true) {
        const canvas = document.createElement("canvas");
        canvas.width = SIZE;
        canvas.height = SIZE;
        const ctx = canvas.getContext("2d");

        ctx.fillStyle = "#000000";
        ctx.fillRect(0, 0, SIZE, SIZE);

        roundedRectPath(ctx, 3, 3, SIZE - 6, SIZE - 6, 16);
        ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
        ctx.lineWidth = 1.5;
        ctx.stroke();

        ctx.save();
        drawGlyph(ctx, glyphKey || "book", 72, withBottomBar ? 64 : 72, 1.55);
        ctx.restore();

        if (withBottomBar) {
            ctx.save();
            ctx.fillStyle = "#00f0ff";
            roundedRectPath(ctx, 28, 130, 88, 6, 3);
            ctx.fill();
            ctx.restore();
        }

        return canvas.toDataURL("image/png");
    }

    function generatePageNavIcons(glyphKey, labelText) {
        return {
            defaultUri: renderPageNavIcon(glyphKey, labelText, false),
            pressedUri: renderPageNavIcon(glyphKey, labelText, true)
        };
    }

    global.SCIconGenerator = {
        generateCitizenKeyIcons,
        renderOledMinimalIcon,
        resolveGlyphForAction,
        renderPageNavIcon,
        renderGlyphOnlyIcon,
        generatePageNavIcons
    };
})(window);
