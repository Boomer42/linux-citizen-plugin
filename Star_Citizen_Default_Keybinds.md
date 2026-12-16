# Star Citizen Default Keybinds Reference (Alpha 4.10 / 5.0 Ready)

This file is synchronized directly from Star Citizen's official `defaultProfile.xml` and `global.ini` (Alpha 4.10.201, ready for Alpha 5.0).
The plugin automatically reads this file on startup to populate baseline defaults and merges any custom rebinds from your `actionmaps.xml`.
To add or override a keybind when a future patch drops, simply edit or append a row with the exact `Internal ID` and `Key` (or `none` if unbound by default).

## 1. General - Interactions & Quick Keys
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Interaction Mode | `f` | `pc_interaction_mode` |
| Activate Inner Thought | `mouse2` | `pc_interaction_select` |
| Activate Inner Thought | `mouse1` | `pc_select` |
| Focus | `mouse3` | `pc_focus` |
| Interaction Mode Zoom In | `mwheel_up` | `pc_zoom_in` |
| Interaction Mode Zoom Out | `mwheel_down` | `pc_zoom_out` |
| MFD Left | `a` | `pc_screen_focus_left` |
| MFD Right | `d` | `pc_screen_focus_right` |
| MFD Up | `w` | `pc_screen_focus_up` |
| MFD Down | `s` | `pc_screen_focus_down` |
| Personal Inner Thought (PIT) | `lalt+f` | `pc_personal_thought` |
| Inventory Orbit Camera Mode | `mouse2` | `pc_camera_orbit` |
| Exit | `np_0` | `pc_personal_back` |
| Toggle Inventory (short press) | `i` | `pc_pit_inventory` |
| Toggle Loot Screen (hold) | `i` | `pc_pit_looting` |
| Toggle Looting View | `tab` | `pc_pit_looting_toggle_view` |
| Looting - Toggle Weapon Attachments | `q` | `pc_pit_looting_toggle_weapon_attachments` |
| Drop Item | `none` | `pc_pit_item_drop` |
| Store All Commodities | `none` | `pc_pit_empty_backpack` |
| Player Actions - PIT Category | `none` | `pc_pit_player_actions` |
| Emotes - PIT Category | `none` | `pc_pit_emotes` |
| Ship Systems - PIT Category | `none` | `pc_pit_ship_systems` |
| Flight Systems - PIT Category | `none` | `pc_pit_flight_systems` |
| Vehicle Actions - PIT Category | `none` | `pc_pit_vehicle_actions` |
| Weapon Systems - PIT Category | `none` | `pc_pit_weapons_systems` |
| Remote Turret - PIT Category | `none` | `pc_pit_remote_turrets` |
| Item Actions - PIT Category | `none` | `pc_pit_item_actions` |
| Weapon Selection - PIT Category | `none` | `pc_pit_weapon_selection` |
| Mobiglas Actions - PIT Category | `none` | `pc_pit_mobiglas_actions` |
| Mining Mode Actions - PIT Category | `lalt+m` | `pc_pit_miningmode_actions` |
| Weapon Select Radial Menu | `1` | `pc_qs_weapons_pit_primary` |
| Weapon Select Radial Menu | `2` | `pc_qs_weapons_pit_secondary` |
| Weapon Select Radial Menu | `3` | `pc_qs_weapons_pit_sidearm` |
| Throwable Select Radial Menu | `g` | `pc_qs_grenades` |
| Consumable Select Radial Menu | `4` | `pc_qs_consumables` |

## 2. General - Social & Misc
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Re-spawn | `f` | `respawn` |
| Exit seat | `y` | `pl_exit` |
| Notifications - Accept Prompt | `lbracket` | `notification_accept` |
| Notifications - Decline Prompt | `rbracket` | `notification_decline` |
| CommLink App (Toggle) | `f11` | `toggle_contact` |
| Chat Window (Toggle) | `f12` | `toggle_chat` |
| Cycle Chat Lobby | `tab` | `cycle_chat_lobby` |

## 3. General - Invites & Notifications
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Accept Invite | `lbracket` | `ui_notification_accept` |
| Reject Invite | `rbracket` | `ui_notification_decline` |
| Ignore Invite (hold) | `rbracket` | `ui_notification_ignore` |

## 4. Flight - Movement
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Pitch up | `down` | `v_pitch_up` |
| Pitch down | `up` | `v_pitch_down` |
| Yaw left | `left` | `v_yaw_left` |
| Yaw right | `right` | `v_yaw_right` |
| Roll left | `q` | `v_roll_left` |
| Roll right | `e` | `v_roll_right` |
| Roll | `none` | `v_roll_mouse` |
| Cycle mouse mode (VJoy / Relative) | `none` | `v_toggle_relative_mouse_mode` |
| Swap Yaw / Roll (Toggle) | `none` | `v_toggle_yaw_roll_swap` |
| Strafe up (abs.) | `space` | `v_strafe_up` |
| Strafe down (abs.) | `lctrl` | `v_strafe_down` |
| Strafe up / down (abs.) | `none` | `v_strafe_vertical` |
| Strafe left (abs.) | `a` | `v_strafe_left` |
| Strafe right (abs.) | `d` | `v_strafe_right` |
| Throttle - Increase | `w` | `v_strafe_forward` |
| Throttle - Decrease | `s` | `v_strafe_back` |
| Throttle - Forward / Back Invert | `none` | `v_strafe_longitudinal_invert` |
| Throttle - Cruise Mode - Toggle | `lalt+c` | `v_ifcs_throttle_swap_mode` |
| Throttle - Cruise Mode - Enable | `none` | `v_ifcs_throttle_set_sticky` |
| Throttle - Cruise Mode - Disable | `none` | `v_ifcs_throttle_set_normal` |
| Throttle - Trim - Set (Long Press) | `none` | `v_strafe_trim_set_long` |
| Throttle - Trim - Set (Short Press) | `none` | `v_strafe_trim_set_short` |
| Throttle - Trim - Set To 100% (Long Press) | `none` | `v_strafe_trim_set_100_long` |
| Throttle - Trim - Set To 100% (Short Press) | `none` | `v_strafe_trim_set_100_short` |
| Throttle - Trim - Set To 50% (Long Press) | `none` | `v_strafe_trim_set_50_long` |
| Throttle - Trim - Set To 50% (Short Press) | `none` | `v_strafe_trim_set_50_short` |
| Throttle - Trim - Release (Long Press) | `x` | `v_strafe_trim_reset_long` |
| Throttle - Trim - Release (Short Press) | `x` | `v_strafe_trim_reset_short` |
| Enable / Disable decoupled mode | `c` | `v_ifcs_vector_decoupling_toggle` |
| Enable decoupled mode | `none` | `v_ifcs_vector_decoupling_on` |
| Disable decoupled mode | `none` | `v_ifcs_vector_decoupling_off` |
| Boost | `lshift` | `v_afterburner` |
| Speed Limiter - Increase (hold) | `none` | `v_ifcs_speed_limiter_up` |
| Speed Limiter - Decrease (hold) | `none` | `v_ifcs_speed_limiter_down` |
| Speed Limiter - Step Up (tap) | `lalt+mwheel_up` | `v_ifcs_speed_limiter_increment` |
| Speed Limiter - Step Down (tap) | `lalt+mwheel_down` | `v_ifcs_speed_limiter_decrement` |
| Speed Limiter - Enable / Disable | `none` | `v_ifcs_speed_limiter_toggle` |
| Speed Limiter - Enable | `none` | `v_ifcs_speed_limiter_on` |
| Speed Limiter - Disable | `none` | `v_ifcs_speed_limiter_off` |
| Acceleration Limiter - Increase (hold) | `none` | `v_accel_range_up` |
| Acceleration Limiter - Decrease (hold) | `none` | `v_accel_range_down` |
| Acceleration Limiter - Step Up (tap) | `ralt+mwheel_up` | `v_accel_range_increment` |
| Acceleration Limiter - Step Down (tap) | `ralt+mwheel_down` | `v_accel_range_decrement` |
| Spacebrake | `x` | `v_space_brake` |
| Lock Pitch / Yaw Movement (Toggle / Hold) | `rshift` | `v_lock_rotation` |
| G-Force safety on | `none` | `v_ifcs_gsafe_on` |
| G-Force safety off | `none` | `v_ifcs_gsafe_off` |
| G-Force Safety On/Off (Toggle / Hold) | `none` | `v_ifcs_toggle_gforce_safety` |
| E.S.P. - Toggle On / Off (Press) | `none` | `v_ifcs_toggle_esp` |
| E.S.P. - Enable Temporarily (Hold) | `none` | `v_ifcs_esp_hold` |
| Landing System (Toggle) | `n` | `v_toggle_landing_system` |
| Landing System (Deploy) | `none` | `v_deploy_landing_system` |
| Landing System (Retract) | `none` | `v_retract_landing_system` |
| Toggle VTOL | `k` | `v_vtol_toggle` |
| Enable VTOL | `none` | `v_vtol_on` |
| Disable VTOL | `none` | `v_vtol_off` |
| Expand Configuration | `none` | `v_transform_deploy` |
| Retract Configuration | `none` | `v_transform_retract` |
| Cycle Configuration | `lalt+k` | `v_transform_cycle` |
| Autoland | `n` | `v_autoland` |
| Request Landing | `lalt+n` | `v_atc_request` |
| Request Cargo Loading | `ralt+n` | `v_atc_loading_area_request` |
| Cycle Master Mode (Short Press) | `none` | `v_master_mode_cycle` |
| Cycle Master Mode (Long Press) | `b` | `v_master_mode_cycle_long` |
| Set Master Mode to Nav | `none` | `v_master_mode_set_nav` |
| Set Master Mode to SCM | `none` | `v_master_mode_set_scm` |
| Jump Drive - Request Jump | `mouse1` | `v_toggle_jump_request` |
| IFCS - Gravity Compensation - Toggle | `none` | `v_ifcs_gravity_compensation_toggle` |
| IFCS - Gravity Compensation - Enable | `none` | `v_ifcs_gravity_compensation_on` |
| IFCS - Gravity Compensation - Disable | `none` | `v_ifcs_gravity_compensation_off` |
| IFCS - Wind Compensation - Toggle | `none` | `v_ifcs_wind_compensation_toggle` |
| IFCS - Wind Compensation - Enable | `none` | `v_ifcs_wind_compensation_on` |
| IFCS - Wind Compensation - Disable | `none` | `v_ifcs_wind_compensation_off` |
| Automatic Precision Mode - Toggle | `none` | `v_auto_precision_mode_toggle` |
| Automatic Precision Mode - Enable | `none` | `v_auto_precision_mode_on` |
| Automatic Precision Mode - Disable | `none` | `v_auto_precision_mode_off` |
| IFCS - Proximity Assist - Toggle | `none` | `v_ifcs_proximity_assist_toggle` |
| IFCS - Proximity Assist - Enable | `none` | `v_ifcs_proximity_assist_on` |
| IFCS - Proximity Assist - Disable | `none` | `v_ifcs_proximity_assist_off` |
| IFCS - Stability - Toggle | `none` | `v_ifcs_stability_toggle` |
| IFCS - Stability - Enable | `none` | `v_ifcs_stability_on` |
| IFCS - Stability - Disable | `none` | `v_ifcs_stability_off` |
| IFCS Command Behaviour Toggle | `none` | `v_ifcs_command_toggle` |
| IFCS Command Behaviour On | `none` | `v_ifcs_command_on` |
| IFCS Command Behaviour Off | `none` | `v_ifcs_command_off` |
| IFCS - Core - Toggle On / Off | `none` | `v_ifcs_core_toggle` |
| IFCS - Core - Enable | `none` | `v_ifcs_core_on` |
| IFCS - Core - Disable | `none` | `v_ifcs_core_off` |
| Reset Flight Accelerometer | `ralt+c` | `v_ifcs_reset_gmeter_max` |
| Advanced HUD - Toggle | `none` | `v_flight_advanced_hud_toggle` |
| Advanced HUD - Enable | `none` | `v_flight_advanced_hud_on` |
| Advanced HUD - Disable | `none` | `v_flight_advanced_hud_off` |

## 5. Flight - Cockpit
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Self Destruct | `backspace` | `v_self_destruct` |
| Increase Cooler Rate | `none` | `v_cooler_throttle_up` |
| Decrease Cooler Rate | `none` | `v_cooler_throttle_down` |
| Flight / Systems Ready | `ralt+r` | `v_flightready` |
| Open/Close Doors (Toggle) | `none` | `v_toggle_all_doors` |
| Open All Doors | `none` | `v_open_all_doors` |
| Close All Doors | `none` | `v_close_all_doors` |
| Lock/Unlock Doors (Toggle) | `none` | `v_toggle_all_doorlocks` |
| Lock All Doors | `none` | `v_lock_all_doors` |
| Unlock All Doors | `none` | `v_unlock_all_doors` |
| Port Lock Toggle All | `ralt+k` | `v_toggle_all_portlocks` |
| Port Lock All | `none` | `v_lock_all_ports` |
| Port Unlock All | `none` | `v_unlock_all_ports` |

## 6. Flight - Seats & Operator Modes
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Emergency Exit Seat | `lshift+u` | `v_emergency_exit` |
| Eject | `ralt+y` | `v_eject` |
| Look behind | `comma` | `v_view_look_behind` |
| Toggle Mining Operator Mode | `none` | `v_toggle_mining_mode` |
| Toggle Salvage Operator Mode | `none` | `v_toggle_salvage_mode` |
| Cycle Industrial Operator Modes | `m` | `v_cycle_industrial_mode` |
| Toggle Refuel Operator Mode | `m` | `v_toggle_refuel_mode` |
| Toggle Scanning Operator Mode | `v` | `v_toggle_scan_mode` |
| Toggle Quantum Operator Mode | `none` | `v_toggle_quantum_mode` |
| Toggle Missile Operator Mode | `none` | `v_toggle_missile_mode` |
| Toggle Guns Operator Mode | `none` | `v_toggle_guns_mode` |
| Toggle Flight Operator Mode | `none` | `v_toggle_flight_mode` |
| Set Mining Operator Mode | `none` | `v_set_mining_mode` |
| Set Salvage Operator Mode | `none` | `v_set_salvage_mode` |
| Set Refuel Operator Mode | `none` | `v_set_refuel_mode` |
| Set Scanning Operator Mode | `none` | `v_set_scan_mode` |
| Set Quantum Operator Mode | `none` | `v_set_quantum_mode` |
| Set Missile Operator Mode | `none` | `v_set_missile_mode` |
| Set Guns Operator Mode | `none` | `v_set_guns_mode` |
| Set Flight Operator Mode | `none` | `v_set_flight_mode` |
| Enter Remote Turret 1 | `none` | `v_enter_remote_turret_1` |
| Enter Remote Turret 2 | `none` | `v_enter_remote_turret_2` |
| Enter Remote Turret 3 | `none` | `v_enter_remote_turret_3` |
| Next Operator Mode | `mouse3` | `v_operator_mode_cycle_forward` |
| Previous Operator Mode | `none` | `v_operator_mode_cycle_back` |
| Light Amplification Toggle | `ralt+l` | `v_light_amplification_toggle` |
| Light Amplification On | `none` | `v_light_amplification_on` |
| Light Amplification Off | `none` | `v_light_amplification_off` |

## 7. Flight - Power & Engineering
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Toggle Power - All | `u` | `v_power_toggle` |
| Set Power On | `none` | `v_power_set_on` |
| Set Power Off | `none` | `v_power_set_off` |
| Toggle Power - Thrusters | `i` | `v_power_toggle_thrusters` |
| Set Thrusters Power On | `none` | `v_power_set_thrusters_on` |
| Set Thrusters Power Off | `none` | `v_power_set_thrusters_off` |
| Toggle Power - Shields | `o` | `v_power_toggle_shields` |
| Set Shields Power On | `none` | `v_power_set_shields_on` |
| Set Shields Power Off | `none` | `v_power_set_shields_off` |
| Toggle Power - Weapons | `p` | `v_power_toggle_weapons` |
| Set Weapons Power On | `none` | `v_power_set_weapons_on` |
| Set Weapons Power Off | `none` | `v_power_set_weapons_off` |
| Decrease Throttle | `f9` | `v_power_throttle_down` |
| Decrease Throttle to Min | `f9` | `v_power_throttle_min` |
| Increase Throttle | `f10` | `v_power_throttle_up` |
| Increase Throttle to Max | `f10` | `v_power_throttle_max` |
| Engines - Increase (Tap) | `f6` | `v_engineering_assignment_engine_increase` |
| Engines - Decrease (Tap) | `lalt+f6` | `v_engineering_assignment_engine_decrease` |
| Engines - Set to Max (Hold) | `f6` | `v_engineering_assignment_engine_max` |
| Engines - Set to Min (Hold) | `lalt+f6` | `v_engineering_assignment_engine_min` |
| Shields - Increase (Tap) | `f7` | `v_engineering_assignment_shields_increase` |
| Shields - Decrease (Tap) | `lalt+f7` | `v_engineering_assignment_shields_decrease` |
| Shields - Set to Max (Hold) | `f7` | `v_engineering_assignment_shields_max` |
| Shields - Set to Min (Hold) | `lalt+f7` | `v_engineering_assignment_shields_min` |
| Weapons - Increase (Tap) | `f5` | `v_engineering_assignment_weapons_increase` |
| Weapons - Decrease (Tap) | `lalt+f5` | `v_engineering_assignment_weapons_decrease` |
| Weapons - Set to Max (Hold) | `f5` | `v_engineering_assignment_weapons_max` |
| Weapons - Set to Min (Hold) | `lalt+f5` | `v_engineering_assignment_weapons_min` |
| Reset Assignments | `f8` | `v_engineering_assignment_reset` |

## 8. Flight - Weapons
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Gimbal State - Toggle Locked / Unlocked | `g` | `v_weapon_gimbals_state_toggle` |
| Gimbal State - Set Locked | `none` | `v_weapon_gimbals_state_set_locked` |
| Gimbal State - Set Unlocked | `none` | `v_weapon_gimbals_state_set_unlocked` |
| Gimbal State - Unlocked - Cycle Source (VJoy / View) | `none` | `v_weapon_gimbals_unlocked_cycle_source` |
| Aim Mode - Cycle | `ralt+g` | `v_weapon_aim_type_cycle` |
| Aim Mode - Set to PIP Aiming | `none` | `v_weapon_aim_type_set_pip_aiming` |
| Aim Mode - Set to Painting | `none` | `v_weapon_aim_type_set_painting` |
| Aim Mode - Set to Automatic | `none` | `v_weapon_aim_type_set_auto` |
| Staggered Fire - Toggle On / Off | `none` | `v_weapon_staggered_fire_toggle` |
| Staggered Fire - On | `none` | `v_weapon_staggered_fire_on` |
| Staggered Fire - Off | `none` | `v_weapon_staggered_fire_off` |
| Suppress Aim Assists (Hold) | `none` | `v_weapon_suppress_aim_assists_hold` |
| Toggle Lead / Lag PIPs | `none` | `v_weapon_pip_toggle_lead_lag` |
| Set Lag PIPs | `none` | `v_weapon_pip_set_lag` |
| Set Lead PIPs | `none` | `v_weapon_pip_set_lead` |
| PIP Combination Type: Toggle | `none` | `v_weapon_pip_combination_type_toggle` |
| PIP Combination Type: Set One PIP Per Weapon | `none` | `v_weapon_pip_combination_type_set_single` |
| PIP Combination Type: Set One PIP Per Weapon Type | `none` | `v_weapon_pip_combination_type_set_combined_weapon_group` |
| PIP Precision Lines Toggle | `none` | `v_weapon_pip_prec_line_toggle` |
| PIP Precision Lines On | `none` | `v_weapon_pip_prec_line_on` |
| PIP Precision Lines Off | `none` | `v_weapon_pip_prec_line_off` |
| PIP Fading Toggle | `none` | `v_weapon_pip_fade_toggle` |
| PIP Fading On | `none` | `v_weapon_pip_fade_on` |
| PIP Fading Off | `none` | `v_weapon_pip_fade_off` |
| Gunnery UI Magnification Toggle | `none` | `v_weapon_ui_scale_toggle` |
| Gunnery UI Magnification On | `none` | `v_weapon_ui_scale_on` |
| Gunnery UI Magnification Off | `none` | `v_weapon_ui_scale_off` |
| Manual Convergence Distance (rel.) | `none` | `v_weapon_convergence_distance_rel` |
| Manual Convergence Distance - Increase | `none` | `v_weapon_convergence_distance_rel_increase` |
| Manual Convergence Distance - Decrease | `none` | `v_weapon_convergence_distance_rel_decrease` |
| Manual Convergence Distance - Reset | `none` | `v_weapon_convergence_distance_set_default` |
| Weapon Preset - Fire | `mouse1` | `v_weapon_preset_attack` |
| Weapon Presets - Fire Guns Group 1 | `none` | `v_weapon_preset_fire_guns0` |
| Weapon Presets - Fire Guns Group 2 | `none` | `v_weapon_preset_fire_guns1` |
| Weapon Presets - Fire Guns Group 3 | `none` | `v_weapon_preset_fire_guns2` |
| Weapon Presets - Fire Guns Group 4 | `none` | `v_weapon_preset_fire_guns3` |
| Weapon Presets - Next | `mwheel_down` | `v_weapon_preset_next` |
| Weapon Presets - Previous | `mwheel_up` | `v_weapon_preset_prev` |
| Weapon Presets - Next (Overflow) | `none` | `v_weapon_preset_next_overflow` |
| Weapon Presets - Previous (Overflow) | `none` | `v_weapon_preset_prev_overflow` |
| Weapon Presets - Set Guns Group 1 | `none` | `v_weapon_preset_guns0` |
| Weapon Presets - Set Guns Group 2 | `none` | `v_weapon_preset_guns1` |
| Weapon Presets - Set Guns Group 3 | `none` | `v_weapon_preset_guns2` |
| Weapon Presets - Set Guns Group 4 | `none` | `v_weapon_preset_guns3` |
| Weapon Presets - Set EMPs | `none` | `v_weapon_preset_emp` |
| Weapon Presets - Set Quantum Jammers (short range) | `none` | `v_weapon_preset_qid_jammer` |
| Weapon Presets - Set Quantum Snares / Pulse (long range) | `none` | `v_weapon_preset_qid_pulse` |
| Weapon Presets - Set QIDs | `none` | `v_weapon_preset_qid` |

## 9. Flight - Missiles
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Launch Missiles (Tap) | `mouse1` | `v_weapon_toggle_launch_missile` |
| Launch Missiles (Hold) | `none` | `v_weapon_launch_missile` |
| Cycle Next Missile Type | `mwheel_down` | `v_weapon_cycle_missile_fwd` |
| Cycle Previous Missile Type | `mwheel_up` | `v_weapon_cycle_missile_back` |
| Increase Number of Armed Missiles | `g` | `v_weapon_increase_max_missiles` |
| Decrease Number of Armed Missiles | `none` | `v_weapon_decrease_max_missiles` |
| Reset Number of Armed Missiles | `lalt+g` | `v_weapon_reset_max_missiles` |
| Bombs - Toggle Desired Impact Point (Tap) | `lalt+b` | `v_weapon_bombing_toggle_desired_impact_point` |
| Bombs - Toggle Desired Impact Point (Hold) | `none` | `v_weapon_bombing_toggle_desired_impact_point_hold` |
| Bombs - Increase HUD Range | `none` | `v_weapon_bombing_hud_range_increase` |
| Bombs - Decrease HUD Range | `none` | `v_weapon_bombing_hud_range_decrease` |
| Bombs - Reset HUD Range | `none` | `v_weapon_bombing_hud_range_reset` |
| Enable Cinematic Camera (Toggle) | `none` | `v_weapon_launch_missile_cinematic` |
| Enable Cinematic Camera (Hold) | `none` | `v_weapon_launch_missile_cinematic_hold` |

## 10. Flight - Shields & Countermeasures
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Decoy - Launch Burst (tap), Set and Launch Burst (hold) | `h` | `v_weapon_countermeasure_decoy_launch` |
| Decoy - Increase Burst Size (tap) | `ralt+h` | `v_weapon_countermeasure_decoy_burst_increase` |
| Decoy - Decrease Burst Size (tap) | `lalt+h` | `v_weapon_countermeasure_decoy_burst_decrease` |
| Decoy - Panic Launch (tap) | `none` | `v_weapon_countermeasure_decoy_launch_panic` |
| Noise - Deploy (Tap) | `j` | `v_weapon_countermeasure_noise_launch` |
| Shield raise level front | `none` | `v_shield_raise_level_forward` |
| Shield raise level back | `none` | `v_shield_raise_level_back` |
| Shield raise level left | `none` | `v_shield_raise_level_left` |
| Shield raise level right | `none` | `v_shield_raise_level_right` |
| Shield raise level top | `none` | `v_shield_raise_level_up` |
| Shield raise level bottom | `none` | `v_shield_raise_level_down` |
| Shield reset levels | `none` | `v_shield_reset_level` |

## 11. Flight - Targeting
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Auto Targeting - Toggle On/Off (Long Press) | `t` | `v_auto_targeting_toggle_long` |
| Auto Targeting - Toggle On/Off (Short Press) | `none` | `v_auto_targeting_toggle_short` |
| Auto Targeting - Toggle On (Short Press) | `none` | `v_auto_targeting_enable_short` |
| Auto Targeting - Toggle On (Long Press) | `none` | `v_auto_targeting_enable_long` |
| Auto Targeting - Toggle Off (Short Press) | `none` | `v_auto_targeting_disable_short` |
| Auto Targeting - Toggle Off (Long Press) | `none` | `v_auto_targeting_disable_long` |
| Pin Index 1 - Lock / Unlock Pinned Target | `1` | `v_target_toggle_lock_index_1` |
| Pin Index 2 - Lock / Unlock Pinned Target | `2` | `v_target_toggle_lock_index_2` |
| Pin Index 3 - Lock / Unlock Pinned Target | `3` | `v_target_toggle_lock_index_3` |
| Pin Index 1 - Pin / Unpin Selected Target | `lalt+1` | `v_target_toggle_pin_index_1` |
| Pin Index 2 - Pin / Unpin Selected Target | `lalt+2` | `v_target_toggle_pin_index_2` |
| Pin Index 3 - Pin / Unpin Selected Target | `lalt+3` | `v_target_toggle_pin_index_3` |
| Pin Index 1 - Pin / Unpin Selected Target (Hold) | `none` | `v_target_toggle_pin_index_1_hold` |
| Pin Index 2 - Pin / Unpin Selected Target (Hold) | `none` | `v_target_toggle_pin_index_2_hold` |
| Pin Index 3 - Pin / Unpin Selected Target (Hold) | `none` | `v_target_toggle_pin_index_3_hold` |
| Pin Selected Target | `none` | `v_target_pin_selected` |
| Unpin Selected Target | `none` | `v_target_unpin_selected` |
| Pin Selected Target (Hold) | `none` | `v_target_pin_selected_hold` |
| Unpin Selected Target (Hold) | `none` | `v_target_unpin_selected_hold` |
| Remove All Pinned Targets | `0` | `v_target_remove_all_pins` |
| Lock Selected Target | `none` | `v_target_lock_selected` |
| Unlock Current Target | `lalt+t` | `v_target_unlock` |
| Enable / Disable Look Ahead | `lalt+l` | `v_look_ahead_enable` |
| Enable / Disable Target Padlock (Toggle, Hold) | `none` | `v_look_ahead_start_target_tracking` |
| Auto Zoom On Selected Target On / Off (Toggle, Hold) | `none` | `v_target_tracking_auto_zoom` |

## 12. Flight - Target Cycling
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Lock Target Under Reticle | `none` | `v_target_under_reticle` |
| Cycle Lock - In View - Back | `none` | `v_target_cycle_in_view_back` |
| Cycle Lock - In View - Forward | `t` | `v_target_cycle_in_view_fwd` |
| Cycle Lock - In View - Under Reticle | `t` | `v_target_cycle_in_view_reset` |
| Cycle Lock - Pinned - Back | `none` | `v_target_cycle_pinned_back` |
| Cycle Lock - Pinned - Forward | `none` | `v_target_cycle_pinned_fwd` |
| Cycle Lock - Pinned - Reset to First | `none` | `v_target_cycle_pinned_reset` |
| Cycle Lock - Attackers - Back | `none` | `v_target_cycle_attacker_back` |
| Cycle Lock - Attackers - Forward | `4` | `v_target_cycle_attacker_fwd` |
| Cycle Lock - Attackers - Reset to Closest | `4` | `v_target_cycle_attacker_reset` |
| Cycle Lock - Hostiles - Back | `none` | `v_target_cycle_hostile_back` |
| Cycle Lock - Hostiles - Forward | `5` | `v_target_cycle_hostile_fwd` |
| Cycle Lock - Hostiles - Reset to Closest | `5` | `v_target_cycle_hostile_reset` |
| Cycle Lock - Friendlies - Back | `none` | `v_target_cycle_friendly_back` |
| Cycle Lock - Friendlies - Forward | `6` | `v_target_cycle_friendly_fwd` |
| Cycle Lock - Friendlies - Reset to Closest | `6` | `v_target_cycle_friendly_reset` |
| Cycle Lock - All - Back | `none` | `v_target_cycle_all_back` |
| Cycle Lock - All - Forward | `7` | `v_target_cycle_all_fwd` |
| Cycle Lock - All - Reset to Closest | `7` | `v_target_cycle_all_reset` |
| Cycle Lock - Sub-Target - Back | `none` | `v_target_cycle_subitem_back` |
| Cycle Lock - Sub-Target - Forward | `r` | `v_target_cycle_subitem_fwd` |
| Cycle Lock - Sub-Target - Reset to Main Target | `lalt+r` | `v_target_cycle_subitem_reset` |

## 13. Flight - Target Hailing
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Hail Target | `9` | `v_target_hail` |

## 14. Flight - Scanning
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Activate Scanning | `mouse1` | `v_scanning_trigger_scan` |
| Increase Scanning Angle | `mwheel_up` | `v_inc_scan_focus_level` |
| Decrease Scanning Angle | `mwheel_down` | `v_dec_scan_focus_level` |

## 15. Flight - Radar
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Activate Ping (Hold & Release) | `tab` | `v_invoke_ping` |

## 16. Flight - Quantum Travel
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Engage Quantum Drive (Hold) | `mouse1` | `v_toggle_qdrive_engagement` |

## 17. Flight - Docking
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Docking\n(Initiate) | `ralt+n` | `v_toggle_docking_request` |
| Toggle Docking Camera | `0` | `v_dock_toggle_view` |

## 18. Flight - HUD
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Cycle Pitch Ladder Mode | `none` | `v_cycle_pitch_ladder_mode` |
| mobiGlas (Toggle) | `f1` | `mobiglas` |
| Scoreboard | `f1` | `v_hud_open_scoreboard` |
| Map | `f2` | `v_starmap` |
| Wipe Helmet Visor | `lalt+x` | `visor_wipe` |

## 19. Flight - Lights
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Headlights (Toggle) | `l` | `v_lights` |
| Headlights\n(Enable) | `none` | `v_lights_on` |
| Headlights\n(Enable) | `none` | `v_lights_off` |

## 20. Flight - MFDs
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| MFD - Cycle Page - Forwards (Short Press) | `lalt+e` | `v_mfd_interact_cycle_forwards_short` |
| MFD - Cycle Page - Forwards (Long Press) | `none` | `v_mfd_interact_cycle_forwards_long` |
| MFD - Cycle Page - Backwards (Short Press) | `lalt+q` | `v_mfd_interact_cycle_backwards_short` |
| MFD - Cycle Page - Backwards (Long Press) | `none` | `v_mfd_interact_cycle_backwards_long` |
| MFD - Movement - Up (Short Press) | `none` | `v_mfd_movement_up_short` |
| MFD - Movement - Up (Long Press) | `none` | `v_mfd_movement_up_long` |
| MFD - Movement - Down (Short Press) | `none` | `v_mfd_movement_down_short` |
| MFD - Movement - Down (Long Press) | `none` | `v_mfd_movement_down_long` |
| MFD - Movement - Left (Short Press) | `none` | `v_mfd_movement_left_short` |
| MFD - Movement - Left (Long Press) | `none` | `v_mfd_movement_left_long` |
| MFD - Movement - Right (Short Press) | `none` | `v_mfd_movement_right_short` |
| MFD - Movement - Right (Long Press) | `none` | `v_mfd_movement_right_long` |
| MFD - Select - Primary (Short Press) | `none` | `v_mfd_soft_select_mfd_primary_short` |
| MFD - Select - Primary (Long Press) | `none` | `v_mfd_soft_select_mfd_primary_long` |
| MFD - Select - Left Cast (Short Press) | `none` | `v_mfd_soft_select_cast_left_short` |
| MFD - Select - Left Cast (Long Press) | `none` | `v_mfd_soft_select_cast_left_long` |
| MFD - Select - Right Cast (Short Press) | `none` | `v_mfd_soft_select_cast_right_short` |
| MFD - Select - Right Cast (Long Press) | `none` | `v_mfd_soft_select_cast_right_long` |
| MFD - Select - MFD 1 (Short Press) | `none` | `v_mfd_soft_select_mfd_1_short` |
| MFD - Select - MFD 1 (Long Press) | `none` | `v_mfd_soft_select_mfd_1_long` |
| MFD - Select - MFD 2 (Short Press) | `none` | `v_mfd_soft_select_mfd_2_short` |
| MFD - Select - MFD 2 (Long Press) | `none` | `v_mfd_soft_select_mfd_2_long` |
| MFD - Select - MFD 3 (Short Press) | `none` | `v_mfd_soft_select_mfd_3_short` |
| MFD - Select - MFD 3 (Long Press) | `none` | `v_mfd_soft_select_mfd_3_long` |
| MFD - Select - MFD 4 (Short Press) | `none` | `v_mfd_soft_select_mfd_4_short` |
| MFD - Select - MFD 4 (Long Press) | `none` | `v_mfd_soft_select_mfd_4_long` |
| MFD - Select - MFD 5 (Short Press) | `none` | `v_mfd_soft_select_mfd_5_short` |
| MFD - Select - MFD 5 (Long Press) | `none` | `v_mfd_soft_select_mfd_5_long` |
| MFD - Select - MFD 6 (Short Press) | `none` | `v_mfd_soft_select_mfd_6_short` |
| MFD - Select - MFD 6 (Long Press) | `none` | `v_mfd_soft_select_mfd_6_long` |
| MFD - Select - MFD 7 (Short Press) | `none` | `v_mfd_soft_select_mfd_7_short` |
| MFD - Select - MFD 7 (Long Press) | `none` | `v_mfd_soft_select_mfd_7_long` |
| MFD - Select - MFD 8 (Short Press) | `none` | `v_mfd_soft_select_mfd_8_short` |
| MFD - Select - MFD 8 (Long Press) | `none` | `v_mfd_soft_select_mfd_8_long` |
| MFD - Select - MFD 9 (Short Press) | `none` | `v_mfd_soft_select_mfd_9_short` |
| MFD - Select - MFD 9 (Long Press) | `none` | `v_mfd_soft_select_mfd_9_long` |
| MFD - Select - MFD 10 (Short Press) | `none` | `v_mfd_soft_select_mfd_10_short` |
| MFD - Select - MDF 10 (Long Press) | `none` | `v_mfd_soft_select_mfd_10_long` |
| MFD - Quick Action - Self Repair All | `none` | `v_mfd_quick_action_repair_all` |
| MFD - Set Page - Self Status (Short Press) | `none` | `v_mfd_select_view_self_status_short` |
| MFD - Set Page - Self Status (Long Press) | `none` | `v_mfd_select_view_self_status_long` |
| MFD - Set Page - Target Status (Short Press) | `none` | `v_mfd_select_view_target_status_short` |
| MFD - Set Page - Target Status (Long Press) | `none` | `v_mfd_select_view_target_status_long` |
| MFD - Set Page - Scanning (Short Press) | `none` | `v_mfd_select_view_scanning_short` |
| MFD - Set Page - Scanning (Long Press) | `none` | `v_mfd_select_view_scanning_long` |
| MFD - Set Page - Vehicle Configuration (Short Press) | `none` | `v_mfd_select_view_configuration_short` |
| MFD - Set Page - Vehicle Configuration (Long Press) | `none` | `v_mfd_select_view_configuration_long` |
| MFD - Set Page - Communications (Short Press) | `none` | `v_mfd_select_view_comms_short` |
| MFD - Set Page - Communications (Long Press) | `none` | `v_mfd_select_view_comms_long` |
| MFD - Set Page - IFCS (Short Press) | `none` | `v_mfd_select_view_ifcs_short` |
| MFD - Set Page - IFCS (Long Press) | `none` | `v_mfd_select_view_ifcs_long` |
| MFD - Set Page - Diagnostics (Short Press) | `none` | `v_mfd_select_view_diagnostics_short` |
| MFD - Set Page - Diagnostics (Long Press) | `none` | `v_mfd_select_view_diagnostics_long` |
| MFD - Set Page - Resource Network (Short Press) | `none` | `v_mfd_select_view_resource_network_short` |
| MFD - Set Page - Resource Network (Long Press) | `none` | `v_mfd_select_view_resource_network_long` |

## 21. Flight - Mining
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Fire Mining Laser (Toggle) | `mouse1` | `v_toggle_mining_laser_fire` |
| Switch Mining Laser (Toggle) | `lalt+mouse1` | `v_toggle_mining_laser_type` |
| Increase Mining Laser Power | `none` | `v_increase_mining_throttle` |
| Decrease Mining Laser Power | `none` | `v_decrease_mining_throttle` |
| Increase / Decrease Mining Laser Power | `none` | `v_mining_throttle` |
| Activate Mining Module (Slot 1) | `lalt+1` | `v_mining_use_consumable1` |
| Activate Mining Module (Slot 2) | `lalt+2` | `v_mining_use_consumable2` |
| Activate Mining Module (Slot 3) | `lalt+3` | `v_mining_use_consumable3` |
| Toggle Laser Beam (High / low) | `lalt+4` | `v_mining_use_permanent_modifier` |
| Jettison Cargo | `lalt+j` | `v_jettison_volatile_cargo` |

## 22. Flight - Salvage
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Tractor Beam Vehicle- Increase Distance | `mwheel_up` | `tractor_beam_vehicle_increase_distance` |
| Tractor Beam Vehicle - Decrease Distance | `mwheel_down` | `tractor_beam_vehicle_decrease_distance` |
| Toggle Fire Focused | `mouse1` | `v_salvage_toggle_fire_focused` |
| Toggle Fire Left | `ralt+a` | `v_salvage_toggle_fire_left` |
| Toggle Fire Right | `ralt+d` | `v_salvage_toggle_fire_right` |
| Toggle Fire Fracture | `ralt+w` | `v_salvage_toggle_fire_fracture` |
| Toggle Fire Disintegrate | `ralt+s` | `v_salvage_toggle_fire_disintegrate` |
| Salvage Mode Gimbal (Toggle) | `g` | `v_salvage_toggle_gimbal_mode` |
| Salvage Mode Gimbal Reset | `lalt+g` | `v_salvage_reset_gimbal` |
| Increase Beam Spacing | `none` | `v_salvage_increase_beam_spacing` |
| Decrease Beam Spacing | `none` | `v_salvage_decrease_beam_spacing` |
| Relative Beam Spacing | `none` | `v_salvage_beam_spacing_rel` |
| Absolute Beam Spacing | `none` | `v_salvage_beam_spacing_abs` |
| Salvage Beam Axis (Toggle) | `lalt+mouse2` | `v_salvage_toggle_beam_spacing_axis` |
| Cycle Focused Salvage Modifiers | `mouse2` | `v_salvage_cycle_modifiers_focused` |
| Cycle Left Salvage Modifiers | `none` | `v_salvage_cycle_modifiers_left` |
| Cycle Right Salvage Modifiers | `none` | `v_salvage_cycle_modifiers_right` |
| Cycle Structural Salvage Modes | `none` | `v_salvage_cycle_modifiers_structural` |
| Focus all salvage heads | `lalt+s` | `v_salvage_focus_all_heads` |
| Focus left salvage head | `lalt+a` | `v_salvage_focus_left` |
| Focus right salvage head | `lalt+d` | `v_salvage_focus_right` |
| Focus Fracture tool | `lalt+w` | `v_salvage_focus_fracture` |
| Focus Disintegration tool | `none` | `v_salvage_focus_disintegrate` |
| Nudge left salvage tool up | `none` | `v_salvage_nudge_up__left` |
| Nudge left salvage tool down | `none` | `v_salvage_nudge_down__left` |
| Nudge left salvage tool left | `none` | `v_salvage_nudge_left__left` |
| Nudge left salvage tool right | `none` | `v_salvage_nudge_right__left` |
| Nudge right salvage tool up | `none` | `v_salvage_nudge_up__right` |
| Nudge right salvage tool down | `none` | `v_salvage_nudge_down__right` |
| Nudge right salvage tool left | `none` | `v_salvage_nudge_left__right` |
| Nudge right salvage tool right | `none` | `v_salvage_nudge_right__right` |

## 23. Turrets - Movement
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Pitch up | `none` | `turret_pitch_up` |
| Pitch down | `none` | `turret_pitch_down` |
| Yaw left | `none` | `turret_yaw_left` |
| Yaw right | `none` | `turret_yaw_right` |
| Toggle Turret Mouse Movement (VJoy, FPS style) | `q` | `turret_toggle_mouse_mode` |
| Turret Mouse Mode - Cycle Modes | `q` | `turret_mouse_mode_cycle` |
| Turret Mouse Mode - VJoy Dragging | `none` | `turret_mouse_mode_set_vjoy` |
| Turret Mouse Mode - Relative Dragging | `none` | `turret_mouse_mode_set_1to1` |
| Turret Mouse Mode - Pointer | `none` | `turret_mouse_mode_set_pointer` |
| Exit Remote Turret | `y` | `turret_remote_exit` |
| Turret Gyro Stabilization (Toggle) | `e` | `turret_gyromode` |
| Next Remote Turret | `d` | `turret_remote_cycle_next` |
| Previous Remote Turret | `a` | `turret_remote_cycle_prev` |

## 24. Turrets - Advanced
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Turret E.S.P. Toggle On / Off | `none` | `turret_esp_toggle` |
| Turret E.S.P. - Enable Temporarily (Hold) | `none` | `turret_esp_hold` |
| Recenter Turret (Hold) | `c` | `turret_recenter` |
| Turret - Speed Limiter - On/Off (Hold/Toggle) | `none` | `turret_limiter_toggle` |
| Turret - Speed Limiter - Increase (rel) | `none` | `turret_limiter_rel_increase` |
| Turret - Speed Limiter - Decrease (rel) | `none` | `turret_limiter_rel_decrease` |
| Change Turret Position | `s` | `turret_change_position` |

## 25. On Foot - All
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Move Left | `a` | `moveleft` |
| Move Right | `d` | `moveright` |
| Move Forward | `w` | `moveforward` |
| Move Backwards | `s` | `moveback` |
| Jump | `space` | `jump` |
| Jump Thrusters - Activate (hold) | `space` | `jump_hold` |
| Jump Thrusters - Release | `space` | `jump_release` |
| Crouch | `c` | `crouch` |
| Prone | `lctrl` | `prone` |
| Sprint | `lshift` | `sprint` |
| Walk | `none` | `walk` |
| Lean Left | `q` | `leanleft` |
| Lean Right | `e` | `leanright` |
| Climb Ledges | `space` | `ledgegrab` |
| Firearm - Attack | `mouse1` | `attack1` |
| Tool - Secondary Fire | `mouse2` | `attackSecondary` |
| Melee - Attack Light Left | `mouse1` | `melee_AttackLightLeft` |
| Melee - Attack Light Right | `mouse2` | `melee_AttackLightRight` |
| Melee - Attack Heavy Left (Hold) | `mouse1` | `melee_AttackHeavyLeft` |
| Melee - Attack Heavy Right (Hold) | `mouse2` | `melee_AttackHeavyRight` |
| Melee - Block (Hold) | `mouse1+mouse2` | `melee_block` |
| Medical Pen - Inject Other | `mouse2` | `melee_AttackSyringeStab` |
| Dodge left | `a` | `melee_dodgeLeft` |
| Dodge Right | `d` | `melee_dodgeRight` |
| Dodge Back | `s` | `melee_dodgeBack` |
| Melee - Attack (Ranged Weapon + Takedowns) | `mouse3` | `weapon_melee` |
| Melee - Attack (Ranged Weapon + Takedowns) | `mouse3` | `takedown_nonLethal` |
| Throw - Overarm & Two-Handed | `mouse1` | `throw_overhand` |
| Throw - Underarm | `mouse2` | `throw_underhand` |
| Aim Down Sight | `mouse2` | `zoom` |
| Interact With Scope (ADS) | `lshift` | `interact_with_scope` |
| Weapon Stance (Toggle) | `lalt+r` | `toggle_lowered` |
| Select Primary Weapon | `1` | `select_primary_pit` |
| Select Secondary Weapon | `2` | `select_secondary_pit` |
| Select Sidearm | `3` | `select_sidearm_pit` |
| Select Melee | `v` | `select_meleeweapon_pit` |
| Select Gadget | `5` | `select_gadget_pit` |
| Unarmed Combat | `6` | `selectUnarmedCombat` |
| Next Weapon | `none` | `nextweapon` |
| Previous Weapon | `none` | `prevweapon` |
| Reload | `r` | `reload` |
| Reload Secondary Fire | `lalt+b` | `reloadSecondary` |
| Repool Ammunition | `lalt+1` | `ammoRepool` |
| Holster Weapon | `r` | `holster` |
| Drop Item | `none` | `drop` |
| Inspect Item | `none` | `inspect` |
| Customize Weapon | `j` | `customize` |
| Hold Breath (ADS) | `lshift` | `stabilize` |
| FPS Underbarrel Attachment Action | `u` | `weapon_auxiliary_action` |
| Change Fire Mode | `b` | `weapon_change_firemode` |
| Weapon Zeroing Decrease | `pgdn` | `weapon_zeroing_decrease` |
| Weapon Zeroing Increase / Auto | `pgup` | `weapon_zeroing_increase` |
| Default Movement Speed Increase | `mwheel_up` | `fixed_speed_increment` |
| Default Movement Speed Decrease | `mwheel_down` | `fixed_speed_decrement` |
| Request Rescue (while Incapacitated) | `m` | `downedRevivalRequest` |
| Flashlight (Toggle) | `t` | `toggle_flashlight` |
| Toggle Equip Helmet | `ralt+h` | `toggleEquipHelmet` |
| Helmet\n(Equip) | `lalt+h` | `toggleAttachHelmet` |
| Default Movement Speed Increase | `none` | `toggleHelmetState` |
| Third Person View (Toggle) | `f4` | `thirdperson` |
| Free View Camera (Hold) | `z` | `free_thirdperson_camera` |
| Zoom Out | `mwheel_down` | `zoom_out` |
| Zoom In | `mwheel_up` | `zoom_in` |
| Recall Last Vehicle | `none` | `ship_recall` |
| Scoreboard | `f1` | `pl_hud_open_scoreboard` |
| Dismiss Corpse Marker | `none` | `dismiss_corpse_marker` |
| Firearm - Attack | `mouse1` | `consume` |
| Port Modification Interact | `mouse1` | `port_modification_select` |
| Force Re-spawn (E.V.A. / On Foot) | `backspace` | `force_respawn` |

## 26. On Foot - Tractor Beam
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Tractor Beam - Increase Distance | `mwheel_up` | `tractor_beam_increase_distance` |
| Tractor Beam - Decrease Distance | `mwheel_down` | `tractor_beam_decrease_distance` |

## 27. On Foot - Incapacitated
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Regen (while Incapacitated) | `backspace` | `incapacitatedRespawn` |

## 28. EVA - Movement
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| View Left | `none` | `eva_view_yaw_left` |
| View Right | `none` | `eva_view_yaw_right` |
| View Up | `none` | `eva_view_pitch_up` |
| View Down | `none` | `eva_view_pitch_down` |
| Roll Left | `q` | `eva_roll_left` |
| Roll Right | `e` | `eva_roll_right` |
| Strafe Up | `space` | `eva_strafe_up` |
| Strafe Down | `lctrl` | `eva_strafe_down` |
| Strafe Up/Down | `none` | `eva_strafe_vertical` |
| Strafe Left | `a` | `eva_strafe_left` |
| Strafe Right | `d` | `eva_strafe_right` |
| Strafe Left/Right | `none` | `eva_strafe_lateral` |
| Strafe Forward | `w` | `eva_strafe_forward` |
| Strafe Backward | `s` | `eva_strafe_back` |
| Strafe Forward/Backward | `none` | `eva_strafe_longitudinal` |
| Brake | `x` | `eva_brake` |
| Boost | `lshift` | `eva_boost` |
| Freelook (Hold) | `z` | `eva_toggle_headlook_mode` |

## 29. EVA - Zero-G Traversal
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Launch from Surface | `space` | `zgt_launch` |
| Detach from Surface | `y` | `zgt_detach` |
| Roll Left | `q` | `zgt_roll_left` |
| Roll Right | `e` | `zgt_roll_right` |

## 30. Ground Vehicles - General
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Horn | `space` | `v_horn` |
| Cycle camera view | `f4` | `v_view_cycle_fwd` |
| Zoom in (3rd person view) | `mwheel_up` | `v_view_zoom_in` |
| Zoom out (3rd person view) | `mwheel_down` | `v_view_zoom_out` |
| Freelook (Hold) | `z` | `v_view_freelook_mode` |

## 31. Ground Vehicles - Movement
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Drive Forward | `w` | `v_move_forward` |
| Drive Backward | `s` | `v_move_back` |
| Yaw Left / Right (Mouse) | `none` | `v_yaw_mouse` |
| Pitch Up / Down (Mouse) | `none` | `v_pitch_mouse` |
| Brake | `x` | `v_brake` |
| Dynamic Zoom In and Out (rel.) | `none` | `v_view_dynamic_zoom_rel` |
| Dynamic Zoom In (rel.) | `none` | `v_view_dynamic_zoom_rel_in` |
| Dynamic Zoom Out (rel.) | `none` | `v_view_dynamic_zoom_rel_out` |
| Dynamic Zoom In and Out (abs.) | `none` | `v_view_dynamic_zoom_abs` |
| Dynamic Zoom Toggle (abs.) | `none` | `v_view_dynamic_zoom_abs_toggle` |
| Boost | `lshift` | `v_boost` |
| Toggle Auto Braking On Idle | `c` | `v_mgv_switch_brake_on_idle` |

## 32. View & Camera - Vehicle
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Look left | `none` | `v_view_yaw_left` |
| Look right | `none` | `v_view_yaw_right` |
| Look up | `none` | `v_view_pitch_up` |
| Look down | `none` | `v_view_pitch_down` |
| Cycle camera orbit mode | `none` | `v_view_mode` |
| Precision Targeting - Hold | `none` | `v_ads_hold` |
| Precision Targeting - Toggle On / Off | `mouse2` | `v_ads_toggle` |
| Precision Targeting - Maximum Zoom (hold) | `mouse2` | `v_ads_stable_max_zoom_hold` |
| Precision Targeting - Toggle Camera Tracking | `ralt+mouse2` | `v_ads_cycle_tracking` |

## 33. View & Camera - Advanced Camera
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Advanced Camera Controls Modifier (Hold) | `f4` | `view_enable_camview_mode` |
| Advanced Camera Controls Modifier (Hold) | `z` | `view_switch_to_alternative` |
| Save View 1 | `np_1` | `view_save_view_1` |
| Save View 2 | `np_2` | `view_save_view_2` |
| Save View 3 | `np_3` | `view_save_view_3` |
| Save View 4 | `np_4` | `view_save_view_4` |
| Save View 5 | `np_5` | `view_save_view_5` |
| Save View 6 | `np_6` | `view_save_view_6` |
| Save View 7 | `np_7` | `view_save_view_7` |
| Save View 8 | `np_8` | `view_save_view_8` |
| Save View 9 | `np_9` | `view_save_view_9` |
| Load View 1 | `np_1` | `view_load_view_1` |
| Load View 2 | `np_2` | `view_load_view_2` |
| Load View 3 | `np_3` | `view_load_view_3` |
| Load View 4 | `np_4` | `view_load_view_4` |
| Load View 5 | `np_5` | `view_load_view_5` |
| Load View 6 | `np_6` | `view_load_view_6` |
| Load View 7 | `np_7` | `view_load_view_7` |
| Load View 8 | `np_8` | `view_load_view_8` |
| Load View 9 | `np_9` | `view_load_view_9` |
| Clear Saved View | `np_0` | `view_reset_saved` |
| X Offset Positive | `right` | `view_move_target_X_pos` |
| X Offset Negative | `left` | `view_move_target_X_neg` |
| Y Offset Positive / Spectator Freecam Focal Point Forward | `up` | `view_move_target_Y_pos` |
| Y Offset Negative / Spectator Freecam Focal Point Backward | `down` | `view_move_target_Y_neg` |
| Z Offset Positive | `pgup` | `view_move_target_Z_pos` |
| Z Offset Negative | `pgdn` | `view_move_target_Z_neg` |
| Increase FoV | `np_add` | `view_fov_in` |
| Decrease FoV | `np_subtract` | `view_fov_out` |
| Increase DoF | `home` | `view_fstop_in` |
| Decrease DoF | `end` | `view_fstop_out` |
| Reset Current View | `np_multiply` | `view_restore_defaults` |

## 34. VOIP, FOIP, Head Tracking & VR
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| [Experimental] VR - Toggle On / Off | `np_divide` | `hmd_toggle` |
| [Experimental] VR - Recenter Device | `np_5` | `hmd_recenter` |
| [Experimental] VR - Toggle Theater Mode | `lalt+np_5` | `hmd_theater_mode_toggle` |
| [Experimental] VR - Visor Toggle On / Off | `none` | `hmd_lens_display_toggle` |
| Enable Head Tracking (Toggle) | `np_divide` | `headtrack_enabled` |
| Head Tracking (Hold) | `none` | `headtrack_hold` |
| Recenter Head Tracking Device (except TrackIR) | `np_5` | `headtrack_recenter_device` |
| Enable / Disable Head Tracking for 3rd Person Camera (Toggle) | `none` | `headtrack_camera_enabled` |
| VOIP Push To Talk | `np_add` | `foip_pushtotalk` |
| VOIP Push To Talk (Proximity only) | `lalt+np_add` | `foip_pushtotalk_proximity` |
| FOIP Selfie Cam | `np_subtract` | `foip_viewownplayer` |
| FOIP Recalibrate | `np_multiply` | `foip_recalibrate` |
| Cycle through audio channels | `np_period` | `foip_cyclechannel` |

## 35. Social - Emotes
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Forward | `np_5` | `emote_cs_forward` |
| Left | `np_1` | `emote_cs_left` |
| Right | `np_3` | `emote_cs_right` |
| Stop | `np_2` | `emote_cs_stop` |
| Yes | `np_4` | `emote_cs_yes` |
| No | `np_6` | `emote_cs_no` |
| Agree | `none` | `emote_agree` |
| Angry | `none` | `emote_angry` |
| At Ease | `none` | `emote_atease` |
| Attention | `none` | `emote_attention` |
| Blah | `none` | `emote_blah` |
| Bored | `none` | `emote_bored` |
| Bow | `none` | `emote_bow` |
| Burp | `none` | `emote_burp` |
| Cheer | `none` | `emote_cheer` |
| Chicken | `none` | `emote_chicken` |
| Clap | `none` | `emote_clap` |
| Come | `none` | `emote_come` |
| Cry | `none` | `emote_cry` |
| Dance | `none` | `emote_dance` |
| Disagree | `none` | `emote_disagree` |
| Failure | `none` | `emote_failure` |
| Flex | `none` | `emote_flex` |
| Flirt | `none` | `emote_flirt` |
| Gasp | `none` | `emote_gasp` |
| Gloat | `none` | `emote_gloat` |
| Greet | `none` | `emote_greet` |
| Laugh | `none` | `emote_laugh` |
| Confirm Launch | `none` | `emote_launch` |
| Point | `none` | `emote_point` |
| Rude | `none` | `emote_rude` |
| Salute | `none` | `emote_salute` |
| Sit | `none` | `emote_sit` |
| Sleep | `none` | `emote_sleep` |
| Smell | `none` | `emote_smell` |
| Taunt | `none` | `emote_taunt` |
| Threaten | `none` | `emote_threaten` |
| Wait | `none` | `emote_wait` |
| Wave | `none` | `emote_wave` |
| Whistle | `none` | `emote_whistle` |

## 36. Misc - Stopwatch
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Reset (Long Press) | `none` | `stopwatch_reset` |
| Start / Pause (Short Press) | `none` | `stopwatch_trigger` |
