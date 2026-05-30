# Star Citizen Default Keybinds Reference (Comprehensive)

This file serves as an exhaustive fallback reference for default Star Citizen keybinds across all gameplay modes, categories, and sub-systems.
The plugin automatically reads this file on startup to populate its baseline defaults. To add new binds, simply add a row with the correct Internal ID and Key.

## 1. General & UI
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Options Menu / Pause | `esc` | `pc_focus` |
| MobiGlas | `f1` | `pc_mobiglas` |
| StarMap (Skyline) | `f2` | `pc_view_mobi_starmap` |
| Mo.Glas Contract Manager | `f3` | `pc_view_mobi_contract_manager` |
| Comms / Chat | `f11` | `pc_view_mobi_commlink` |
| Toggle Chat Visibility | `f12` | `pc_chat_toggle` |
| Open Console | `~` | `pc_console_toggle` |
| Scoreboard (Arena Commander) | `f1` | `v_scoreboard` |
| Suicide / Respawn | `backspace` | `v_self_destruct` |
| Accept Notification | `[` | `social_accept_invite` |
| Reject Notification | `]` | `social_decline_invite` |
| Ignore Notification | `enter` | `social_ignore_invite` |
| Cycle Camera (1st/3rd Person) | `f4` | `pc_camera_cycle` |

## 2. Flight - Movement & Master Modes
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Toggle Master Mode (SCM / NAV) | `b` | `v_master_mode_cycle` |
| Cycle Operator Mode | `mouse3` | `v_operator_mode_cycle` |
| Pitch Up / Down | `mouse_y` | `v_pitch` |
| Yaw Left / Right | `mouse_x` | `v_yaw` |
| Roll Left | `q` | `v_roll_left` |
| Roll Right | `e` | `v_roll_right` |
| Throttle Forward | `w` | `v_move_forward` |
| Throttle Backward | `s` | `v_move_back` |
| Strafe Left | `a` | `v_strafe_left` |
| Strafe Right | `d` | `v_strafe_right` |
| Strafe Up | `space` | `v_strafe_up` |
| Strafe Down | `lctrl` | `v_strafe_down` |
| Spacebrake | `x` | `v_space_brake` |
| Boost | `lshift` | `v_afterburner` |
| Toggle Decoupled Mode | `v` | `v_decoupled_mode_toggle` |
| Cruise Control (Sticky Throttle) | `lalt+c` | `v_cruise_control` |
| Speed Limiter (Analog) | `scroll wheel` | `v_speed_limiter` |
| Speed Limiter Toggle | `c` | `v_speed_limiter_toggle` |
| Acceleration Limiter (Analog) | `ralt+scroll` | `v_accel_limiter` |
| VTOL Toggle | `k` | `v_toggle_vtol` |
| Automatic Landing (Near Pad) | `n` | `v_autoland` |

## 3. Flight - Systems & Power
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Flight Ready | `r` | `v_flight_ready` |
| Power Toggle | `u` | `v_power_toggle` |
| Engines Toggle | `i` | `v_engine_toggle` |
| Weapons Power Toggle | `p` | `v_weapon_toggle` |
| Shields Power Toggle | `o` | `v_shield_toggle` |
| Landing Gear | `n` | `v_toggle_landing_gear` |
| Request Landing/Docking | `lalt+n` | `v_request_landing` |
| Cargo Loading Request | `ralt+n` | `v_request_cargo` |
| Increase Power to Weapons | `f5` | `v_power_cycle_weapon_fwd` |
| Increase Power to Shields | `f6` | `v_power_cycle_shield_fwd` |
| Increase Power to Engines | `f7` | `v_power_cycle_engine_fwd` |
| Reset Power Triangle | `f8` | `v_power_reset_all` |
| Eject | `lalt+y` | `v_eject` |
| Exit Seat | `y` | `v_exit_seat` |

## 4. Flight - Combat
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Fire Weapon Group 1 | `mouse1` | `v_attack1` |
| Fire Weapon Group 2 | `mouse2` | `v_attack2` |
| Gimbal Mode (Cycle) | `g` | `v_weapon_gimbal_mode_cycle` |
| Precision Targeting Mode | `lalt+mouse2` | `v_precision_mode` |
| Fire Missile | `mouse1` | `v_fire_missile` |
| Increase Missile Volley | `g` | `v_increase_missile_volley` |
| Decrease Missile Volley | `lalt+g` | `v_decrease_missile_volley` |
| Deploy Decoy | `h` | `v_weapon_countermeasure_decoy_launch` |
| Deploy Decoy (Panic/Burst) | `h` | `v_weapon_countermeasure_decoy_burst` |
| Deploy Noise | `j` | `v_weapon_countermeasure_noise_launch` |
| Cycle Lead/Lag Pip | `lalt+k` | `v_cycle_lead_lag_pip` |

## 5. Flight - Targeting
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Target Closest Object | `t` | `v_target_closest` |
| Target Closest Hostile | `5` | `v_target_cycle_hostile_fwd` |
| Target Closest Attacker | `4` | `v_target_cycle_attacker` |
| Target Closest Friendly | `6` | `v_target_cycle_friendly_fwd` |
| Sub-Targeting (Cycle Parts) | `r` | `v_target_subsystem` |
| Reset Sub-Targeting | `lalt+r` | `v_target_subsystem_reset` |

## 6. Flight - Radar & Scanning
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Active Ping (Radar) | `tab` | `v_radar_ping` |
| Scanning Mode | `mouse3` | `v_scanning_mode` |
| Scan Target | `mouse1` | `v_scan_target` |
| Increase Ping Angle | `.` | `v_radar_increase_ping_angle` |
| Decrease Ping Angle | `,` | `v_radar_decrease_ping_angle` |
| Spool Quantum Drive | `b` | `v_quantum_spool` |
| Engage Quantum Travel | `mouse1` | `v_quantum_travel` |

## 7. Flight - Mining & Salvage
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Fire Mining Laser | `mouse1` | `v_mining_fire_laser` |
| Cycle Mining Laser | `mouse2` | `v_mining_cycle_laser` |
| Increase Mining Power | `lalt+scroll up` | `v_mining_increase_power` |
| Decrease Mining Power | `lalt+scroll down` | `v_mining_decrease_power` |
| Cycle Extraction/Tractor | `mouse2` | `v_salvage_cycle_extraction` |
| Fracture/Extract Toggle | `mouse2` | `v_mining_fracture_extract_toggle` |
| Jettison Cargo | `lalt+j` | `v_jettison_cargo` |
| Tractor Beam Increase Distance | `lalt+scroll up` | `v_tractor_beam_increase_distance` |
| Tractor Beam Decrease Distance | `lalt+scroll down` | `v_tractor_beam_decrease_distance` |

## 8. On Foot - Movement & General
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Move Forward | `w` | `moveforward` |
| Move Backward | `s` | `moveback` |
| Strafe Left | `a` | `strafeleft` |
| Strafe Right | `d` | `straferight` |
| Jump | `space` | `jump` |
| Crouch | `c` | `crouch` |
| Prone | `lctrl` | `prone` |
| Sprint | `lshift` | `sprint` |
| Lean Left | `q` | `leanleft` |
| Lean Right | `e` | `leanright` |
| Walk/Run Speed | `scroll wheel` | `walk_speed_analog` |
| Interact (Inner Thought) | `f` | `pc_interact` |
| Personal Inventory | `i` | `pc_personal_inventory` |
| Toggle Helmet | `lalt+h` | `toggle_helmet` |
| Wipe Visor | `lalt+x` | `wipe_visor` |
| Flashlight | `t` | `pc_flashlight` |

## 9. On Foot - Weapons & Gadgets
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Primary Weapon 1 | `1` | `primary_weapon_1` |
| Primary Weapon 2 | `2` | `primary_weapon_2` |
| Sidearm | `3` | `sidearm` |
| Gadget (Medpen) | `4` | `gadget_medpen` |
| Multitool | `5` | `multitool` |
| Unarmed | `6` | `unarmed` |
| Fire Weapon | `mouse1` | `attack1` |
| Aim Down Sights (ADS) | `mouse2` | `v_ads` |
| Reload | `r` | `reload` |
| Ammo Repool | `lalt+1` | `ammo_repool` |
| Melee Attack | `mouse3` | `melee_attack` |
| Throw Grenade | `g` | `grenade_throw` |
| Weapon Customize | `j` | `weapon_attachment_customize` |
| Change Fire Mode | `v` | `weapon_mode_toggle` |
| Holster Weapon | `r` | `weapon_holster` |
| Heal Self | `b` | `heal_self` |

## 10. Vehicles (Ground)
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Drive Forward | `w` | `g_move_forward` |
| Drive Backward | `s` | `g_move_back` |
| Steer Left | `a` | `g_steer_left` |
| Steer Right | `d` | `g_steer_right` |
| Brake | `space` | `g_brake` |
| Handbrake | `lctrl` | `g_handbrake` |
| Horn | `h` | `g_horn` |
| Toggle Power | `u` | `g_power_toggle` |
| Toggle Engines | `i` | `g_engine_toggle` |
| Toggle Weapons | `p` | `g_weapon_toggle` |

## 11. View & Camera
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Free Look Toggle | `z` | `v_view_freelook` |
| Advanced Camera Modifier | `f4` | `v_view_advanced_modifier` |
| Look Behind | `.` | `v_view_look_behind` |
| Zoom In | `f+scroll up` | `v_view_zoom_in` |
| Zoom Out | `f+scroll down` | `v_view_zoom_out` |

## 12. Social & FOIP
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Push to Talk | `num+` | `voip_push_to_talk_proximity` |
| FOIP Toggle | `num/` | `foip_toggle` |
| Recalibrate FOIP | `num*` | `foip_recalibrate` |
| Cycle Audio Channel | `num.` | `voip_cycle_channel` |
| Salute | `num1` | `emote_salute` |
| Wave | `num2` | `emote_wave` |
| Agree | `num3` | `emote_agree` |
| Disagree | `num4` | `emote_disagree` |
| Gloat | `num5` | `emote_gloat` |
| Point | `num6` | `emote_point` |
| Flirt | `num7` | `emote_flirt` |
| Threaten | `num8` | `emote_threaten` |
| Laugh | `num9` | `emote_laugh` |
| Cheer | `num0` | `emote_cheer` |

## 13. EVA (Extravehicular Activity)
| Action | Key | Internal ID |
| :--- | :--- | :--- |
| Move Forward | `w` | `e_move_forward` |
| Move Backward | `s` | `e_move_back` |
| Strafe Left | `a` | `e_strafe_left` |
| Strafe Right | `d` | `e_strafe_right` |
| Strafe Up | `space` | `e_strafe_up` |
| Strafe Down | `lctrl` | `e_strafe_down` |
| Roll Left | `q` | `e_roll_left` |
| Roll Right | `e` | `e_roll_right` |
| Boost | `lshift` | `e_boost` |
| Brake | `x` | `e_brake` |

*(Note: This list includes Master Modes and UI interactions to ensure maximum compatibility with the OpenDeck plugin for SC 3.23 and later. If a key is listed as 'none/unbound', it exists in the game menus but must be assigned manually.)*
