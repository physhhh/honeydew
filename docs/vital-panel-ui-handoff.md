# Vital 面板 UI 重设交接

目标：重新设计 Vital（模块 1010）的手机面板。**只改 UI 表现层，音频引擎、参数索引、参数律一概不动。**
现有面板是一次性把 47 个参数挤进 7 个 tab 的粗糙排布，在手机上旋钮过小、标签含糊，需要重做。

## 相关文件与注册点

- 面板树：`src/panels/inst/vital.rs`（`panel()` + 测试里的 `REFERENCE`）。
- 模块注册：`src/panels/inst/mod.rs:23`（`1010 => vital`）。
- 面板框架构建器：`src/panels/build.rs`（`hstack/vstack/layer/knob/v_slider/h_slider/toggle/toggle_right/
  spinner/list/tabs/button/text/display/menu_button/spacer/separator/arc/tag/graph_knob/xy_pad`；Part 的
  `.w/.h/.margins/.mt/.mr/.mb/.ml/.show/.p/.label_fn/.items/.value_text/...`）。
- 参数表（改 UI 时只读）：`src/params/vital.rs`（47 个 spec，`VITAL` 数组，索引即参数号）；
  行表 `src/params/inst_rows.rs` 的 1010 行、`src/params/step_tests.rs` 的 SELECTORS、`src/params/inst_tests.rs`
  的 OVERVIEW（`(1010, "Vital", "Vital", 47, &[…7 个 tab…])`）——**tab 数量/名字若变，OVERVIEW 的第 5 项要跟着变**。

## 47 个参数（索引 → 名称）

0 Enable · 1 Frame · 2 Unison · 3 Detune · 4 Distortion · 5 Distort Amt · 6 Osc Level · 7 Cutoff ·
8 Resonance · 9 Blend · 10 Style · 11 Filter Amt · 12 Amp Attack · 13 Amp Decay · 14 Sustain ·
15 Amp Release · 16 Filter Attack · 17 Filter Decay · 18 Filter Sustain · 19 Filter Release · 20 LFO Rate ·
21 LFO Amt · 22 LFO Fade · 23 Morph · 24 Morph Amt · 25 Source 1 · 26 Dest 1 · 27 Amount 1 · 28 Source 2 ·
29 Dest 2 · 30 Amount 2 · 31 Source 3 · 32 Dest 3 · 33 Amount 3 · 34 Model · 35 LFO Wave · 36 Detune Power ·
37 Stack · 38 Portamento · 39 Pitch Bend · 40 Transpose · 41 FM Amount · 42 RM Amount · 43 LFO Sync ·
44 Keytrack · 45 FM Ratio · 46 LFO Audio。

菜单项（设计 tab 时参考）：Distortion 7 项、Style 6 项、Model 8 项、LFO Wave 6 项、Stack 11 项、
LFO Sync 6 项、Source 5 项、Dest 22 项（`src/params/vital.rs` 的 `DISTORTIONS/STYLES/MODELS/LFO_WAVES/
STACK_STYLES/LFO_SYNCS/SOURCES/DESTINATIONS`）。

## 现有面板（当前实现，供对照）

- `TABS = "OSC · FILTER · ENV · LFO · MORPH · MATRIX · VOICE"`，7 页。
- id 1 = tab 条；OSC 2–9（8 个一排）；FILTER 10–15（6 个一排）；ENV 16–25（两排各 4 旋钮 + 行头文本）；
  LFO 26–29 + 52（4+1 个一排）；MORPH 30–31；MATRIX 32–40（3 行，每行 = 文本 + XyPad + 量旋钮）；
  VOICE 44–48 + 49/50/51（8 个一排）。
- 面板内容宽 14.0 U、高 6.5 U（模块卡 8.5 U）。`REFERENCE` 尺寸 `[14.0, 6.5]`。

## 现有 UI 的问题（重设要解决的点）

1. **一排 8 个旋钮**（OSC、VOICE）→ 每个仅 1.75 U，手机上几乎不可点。
2. **标签含糊/重复**：ENV 页两个 "A/D/S/R" 无前缀；VOICE 页 "FM"/"RM"/"FM Ratio" 混排。
3. **MATRIX 页的 XyPad 没有轴标注**，拖拽意义不明——不如三行「Source 菜单 + Dest 菜单 + Amount 旋钮」
   直白；XyPad 只在能标轴名时保留（`xy_pad(id, x, y)` 的 X/Y 各绑一个参数，`label_fn` 可给动态轴名，
   参考 `src/panels/fx/multi_fx.rs`）。
4. 分组不自然：Detune Power / Stack 属于 unison，却混在 OSC 页尾部；Keytrack/LFO Sync 属于各自主题却挤在
   VOICE 页。
5. MORPH 页只有两个控件，浪费一页；可以并入 OSC 或与 Frame 同页。

## 框架的硬约束（改完必须满足）

- 每个叶子控件 id 唯一；绑定的参数必须存在且控件种类兼容（`src/panels/tests/mod.rs` 的 `check`）。
- `Show::Tab(k)` 的 k 必须小于 tab 数；tab 数/名字变化同步 `src/params/inst_tests.rs` OVERVIEW。
- 叶子标签 = 该控件在默认参数下的 `label_for(defaults)`（想用短标签/动态标签就上 `label_fn`，否则直接用
  参数名）。列表/菜单控件的 items 要与菜单参数一致。
- `REFERENCE`（`src/panels/inst/vital.rs` 测试区）必须与 `panel()` 完全一致，含每个控件的 `[x,y,w,h]`；
  改完跑 `cargo test --lib -- panels::tests::reference`，按失败输出逐行转写几何（px 值 ÷100 = U）。
- 自定义绘图走 `Widget::Display` + `.draw(fn)`（`Draw` 签名在 `src/panels/mod.rs:395`，例子
  `src/panels/fx/analyzer.rs`），可以用来画包络曲线或波表预览——但这是可选加分项，不是必须。
- `xy_pad(id, x, y)`：X、Y 各绑一个参数，两者只能是 Continuous 或 Menu。

## 建议的手机排布（自由发挥，仅供参考）

- 每排最多 4 个旋钮（≥3 U 一个）；不常用的收进 `spinner`/`menu_button`。
- 分组建议：OSC（Frame/Morph/Morph Amt/Level）、UNISON（Unison/Detune/Detune Power/Stack）、
  FILTER（Cutoff/Resonance/Blend/Env Amt + Style/Model 两个菜单，可分两排）、ENV（"Amp"/"Flt" 两行，
  旋钮标 A/D/S/R，行头用 text）、LFO（Rate/Amount/Fade/Wave/Sync/Audio，两排）、
  VOICE（Transpose/Portamento/Pitch Bend/Keytrack 一排，FM/RM/FM Ratio 一排，可改名 "MOD"/"VOICE"）。
- MATRIX 回到三行菜单式（每行 Source 菜单、Dest 菜单、Amount 旋钮）最稳。
- tab 数可以增减；每个参数必须至少出现一次。

## 验收

1. `cargo test --lib -- panels::tests::reference` 通过（含新 REFERENCE）。
2. `cargo test --lib` 全绿（除已知 1–2 条 preset_picker 计时 flaky）；`cargo check --lib --tests` 0 告警。
3. 音频 crate 零改动（`cargo test -p flm-audio --lib` 仍 358 通过）。
4. 手机上每个参数可读可调：标签不截断、旋钮不小于 2 U、tab 名完整。
