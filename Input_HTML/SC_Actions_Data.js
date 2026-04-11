/**
 * SC_Actions_Data.js
 * 
 * Shared list of Star Citizen internal actions.
 * Updated for SC 3.23 / 3.24 / 4.0 Standard Defaults.
 */

window.SC_ACTIONS = [
    // FLIGHT - GENERAL
    { cat: "Flight - General", id: "v_flight_ready", name: "Flight Ready" },
    { cat: "Flight - General", id: "v_eject", name: "Eject" },
    { cat: "Flight - General", id: "v_self_destruct", name: "Self Destruct" },
    { cat: "Flight - General", id: "v_toggle_vtol", name: "VTOL Toggle" },
    { cat: "Flight - General", id: "v_toggle_landing_gear", name: "Landing Gear" },
    { cat: "Flight - General", id: "v_toggle_quantum", name: "Quantum Mode" },
    { cat: "Flight - General", id: "v_quantum_engage", name: "Quantum Engage" },
    { cat: "Flight - General", id: "v_master_mode_cycle", name: "Master Mode Cycle" },
    { cat: "Flight - General", id: "v_decoupled_mode_toggle", name: "Decoupled Toggle" },
    
    // FLIGHT - MOVEMENT
    { cat: "Flight - Movement", id: "v_move_forward", name: "Throttle Up" },
    { cat: "Flight - Movement", id: "v_move_back", name: "Throttle Down" },
    { cat: "Flight - Movement", id: "v_strafe_left", name: "Strafe Left" },
    { cat: "Flight - Movement", id: "v_strafe_right", name: "Strafe Right" },
    { cat: "Flight - Movement", id: "v_strafe_up", name: "Strafe Up" },
    { cat: "Flight - Movement", id: "v_strafe_down", name: "Strafe Down" },
    { cat: "Flight - Movement", id: "v_roll_left", name: "Roll Left" },
    { cat: "Flight - Movement", id: "v_roll_right", name: "Roll Right" },
    { cat: "Flight - Movement", id: "v_afterburner", name: "Afterburner" },
    { cat: "Flight - Movement", id: "v_space_brake", name: "Space Brake" },
    { cat: "Flight - Movement", id: "v_cruise_control", name: "Cruise Control" },

    // FLIGHT - WEAPONS / TARGETING
    { cat: "Flight - Weapons", id: "v_attack_group_1", name: "Fire Group 1" },
    { cat: "Flight - Weapons", id: "v_attack_group_2", name: "Fire Group 2" },
    { cat: "Flight - Weapons", id: "v_missile_launch", name: "Launch Missile" },
    { cat: "Flight - Weapons", id: "v_weapon_cycle_all", name: "Cycle Weapons" },
    { cat: "Flight - Weapons", id: "v_toggle_mining_mode", name: "Mining/Salvage Mode" },
    { cat: "Flight - Targeting", id: "v_target_match_velocity", name: "Match Velocity" },
    { cat: "Flight - Targeting", id: "v_target_unlock_all", name: "Clear Targets" },
    { cat: "Flight - Targeting", id: "v_target_cycle_all_back", name: "Target Prev" },
    { cat: "Flight - Targeting", id: "v_target_cycle_all_fwd", name: "Target Next" },

    // ON FOOT - GENERAL
    { cat: "On Foot - General", id: "moveforward", name: "Move Forward" },
    { cat: "On Foot - General", id: "moveback", name: "Move Backward" },
    { cat: "On Foot - General", id: "jump", name: "Jump" },
    { cat: "On Foot - General", id: "crouch", name: "Crouch" },
    { cat: "On Foot - General", id: "prone", name: "Prone" },
    { cat: "On Foot - General", id: "sprint", name: "Sprint" },
    { cat: "On Foot - General", id: "leanleft", name: "Lean Left" },
    { cat: "On Foot - General", id: "leanright", name: "Lean Right" },

    // ON FOOT - WEAPONS
    { cat: "On Foot - Weapons", id: "attack1", name: "Fire Weapon" },
    { cat: "On Foot - Weapons", id: "reload", name: "Reload" },
    { cat: "On Foot - Weapons", id: "weapon_holster", name: "Holster Weapon" },
    { cat: "On Foot - Weapons", id: "weapon_inspect", name: "Inspect Weapon" },
    { cat: "On Foot - Weapons", id: "weapon_mode_toggle", name: "Fire Mode Toggle" },

    // INTERACTION / UI
    { cat: "Interaction", id: "pc_focus", name: "Interaction (F)" },
    { cat: "Interaction", id: "pc_item_port_focus", name: "Inner Thought" },
    { cat: "Interaction", id: "pc_flashlight", name: "Flashlight" },
    { cat: "Interaction", id: "pc_personal_inventory", name: "Inventory" },
    { cat: "Interaction", id: "pc_mobiglas", name: "MobiGlas" },
    { cat: "Interaction", id: "pc_scanning_toggle", name: "Scan Mode" },
    { cat: "Interaction", id: "pc_view_mobi_starmap", name: "Skyline (Map)" },
    { cat: "Interaction", id: "pc_view_mobi_commlink", name: "Comms" },
];
