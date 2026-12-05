//! Stylesheet: Aufbau wie Swarm II (Seitenleiste, zwei Paneele, Kacheln), Farbwelt wie beim Maono-Tool:
//! monochrome dunkle Basis, tonale Flächen, Haarlinien, gebrochenes Weiß als einziger Akzent.

pub const CSS: &str = r#"
@define-color accent_color #e6e8eb;
@define-color accent_bg_color #e6e8eb;
@define-color accent_fg_color #0f1012;
@define-color window_bg_color #0f1012;
@define-color window_fg_color #e6e8eb;

window.vk, window.vk .stage { background-color: #0f1012; color: #e6e8eb; }

.sidebar { background-color: #0b0c0e; border-right: 1px solid #1b1c1f; padding: 12px 0; }
.sidebar button {
  background: none; box-shadow: none; border-radius: 0; min-width: 56px; min-height: 48px;
  color: #6c717a; border-left: 2px solid transparent;
}
.sidebar button:hover { color: #a3a8b0; }
.sidebar button:checked { color: #e6e8eb; border-left-color: #e6e8eb; background-color: #16171a; }
.sidebar .brand { margin: 4px 0 18px 0; color: #e6e8eb; }

.topbar { padding: 18px 28px 10px 28px; }
.device-name { font-size: 26px; font-weight: 700; letter-spacing: 1px; }
.page-name { font-size: 13px; font-weight: 600; letter-spacing: 2px; color: #6c717a; }
.profile-name { font-size: 13px; font-weight: 700; letter-spacing: 1px; color: #e6e8eb; }
.profile-btn {
  min-width: 40px; min-height: 40px; border-radius: 20px; padding: 0; box-shadow: none;
  background-color: #16171a; border: 1px solid #2a2c31; color: #e6e8eb;
}
.profile-btn:hover { border-color: #6c717a; }

.panel { background-color: #16171a; border: 1px solid #222428; border-radius: 6px; }
.panel-title { font-size: 18px; font-weight: 700; letter-spacing: 1px; }
.hairline { background-color: #222428; min-height: 1px; }

.tabbar > button {
  background: none; box-shadow: none; border-radius: 0; min-height: 0; padding: 6px 0 8px 0;
  margin: 0 12px; border-bottom: 2px solid transparent; font-size: 14px; font-weight: 600;
  letter-spacing: 1px; color: #6c717a;
}
.tabbar > button:hover { color: #a3a8b0; }
.tabbar > button:checked { color: #e6e8eb; border-bottom-color: #e6e8eb; }

.slot {
  background-color: #1e2023; border: 1px solid #2a2c31; border-radius: 4px; min-width: 96px; min-height: 84px;
}
.slot.active { border-color: #e6e8eb; }
.slot .slot-value { font-size: 15px; font-weight: 700; }
.slot .slot-kind { font-size: 11px; color: #6c717a; }
.slot-title { font-size: 12px; font-weight: 600; letter-spacing: 1px; color: #6c717a; }
.slot-title.active { color: #e6e8eb; }

.fn-search { background-color: transparent; border: none; box-shadow: none; color: #e6e8eb; }
.fn-row {
  background: none; box-shadow: none; border-radius: 0; padding: 10px 24px; min-height: 0;
  font-size: 14px; font-weight: 600; letter-spacing: 1px; color: #a3a8b0;
}
.fn-row:hover { color: #e6e8eb; background-color: #1b1c1f; }
.fn-row.current { color: #e6e8eb; }
.fn-head { font-size: 14px; font-weight: 700; letter-spacing: 1px; padding: 10px 24px; color: #e6e8eb; }
.hint { font-size: 13px; color: #6c717a; }
.warn-title { font-size: 13px; font-weight: 700; letter-spacing: 1px; color: #e6e8eb; }

.tile { background: none; border: none; box-shadow: none; padding: 0; border-radius: 6px; }
.tile .tile-face { border-radius: 6px; border: 1px solid #2a2c31; background-color: #1e2023; }
.tile:hover .tile-face { border-color: #6c717a; }
.tile.active .tile-face { border: 2px solid #e6e8eb; }
.tile .tile-name {
  font-size: 15px; font-weight: 700; letter-spacing: 1px; color: #e6e8eb;
  text-shadow: 0 1px 3px rgba(0,0,0,0.9);
}

scale.vk { padding: 8px 0; margin: 0 8px; }
scale.vk trough { min-height: 4px; border-radius: 2px; background-color: #2a2c31; }
scale.vk highlight { border-radius: 2px; background-color: #c9ccd1; }
scale.vk slider {
  min-width: 18px; min-height: 18px; margin: -7px; border-radius: 9px;
  background-color: #f2f3f5; border: none; box-shadow: none;
}
.scale-icon { color: #6c717a; font-size: 16px; }
.power {
  min-width: 44px; min-height: 44px; border-radius: 22px; box-shadow: none;
  background-color: #1e2023; border: 1px solid #2a2c31; color: #e6e8eb;
}
.power:checked { border-color: #e6e8eb; }

.swatch { min-width: 26px; min-height: 26px; border-radius: 999px; padding: 0; box-shadow: none; border: 2px solid transparent; }
.swatch.active { border-color: #e6e8eb; }

.card { background-color: #16171a; border: 1px solid #222428; border-radius: 6px; padding: 18px; }
.card.active { border-color: #e6e8eb; }
.card-title { font-size: 16px; font-weight: 700; letter-spacing: 1px; }
.small { font-size: 12px; color: #6c717a; }
.btn {
  background-color: #1e2023; border: 1px solid #2a2c31; border-radius: 18px; box-shadow: none;
  padding: 6px 18px; font-weight: 600; color: #e6e8eb;
}
.btn:hover { border-color: #6c717a; }
.btn.primary { background-color: #e6e8eb; color: #0f1012; border-color: #e6e8eb; }
entry.vk { background-color: #1e2023; border: 1px solid #2a2c31; box-shadow: none; color: #e6e8eb; }
"#;
