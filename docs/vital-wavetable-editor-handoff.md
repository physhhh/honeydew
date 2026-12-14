# Vital 波表编辑器：剩余两块的交接

状态：Vital 合成器移植的音频路径、参数、面板、JSON 状态都已完成（见 `docs/vital-port.md` /
`docs/vital-handoff.md`，HEAD `e146098` 附近）。只剩两个纯 UI / 数据的块，互不依赖，可分开做。

测试基线：`cargo test -p flm-audio --lib` ≈ 358 通过；`cargo test --lib` ≈ 4569 通过 + 1–2 条已知
`preset_picker` 计时 flaky；`cargo check --lib --tests` 0 告警。文档在 git 之外，提交用
`git add --sparse -f docs/<file>`。

---

## 第 1 块：音频文件导入（`WavetableCreator::init_from_audio_file`）

### 现状

- `crates/audio/src/vital/wavetable_creator.rs` 里已有 `WavetableCreator`（`new` 441、`into_wavetable` 481、
  `init_predefined_waves` 687、`render_all`）、`WaveSource`（`insert_keyframe` 49，关键帧是 `WaveFrame`
  2048 采样 + 频谱）、`WaveFrame`（`crates/audio/src/vital/wave_frame.rs`，`predefined(Shape)`、
  `to_frequency_domain`、`to_time_domain`）。
- 机器上已有 `symphonia`（flac/mp3/vorbis）和 `sample.rs` 的读档路径，可用于解码用户选的音频文件。
- 还没做的是把一段 PCM 变成表。C++ 参考：
  - `WavetableCreator::initFromAudioFile`（`src/common/wavetable/wavetable_creator.cpp:195`）：按
    `AudioFileLoadStyle` 分派到四个函数：
    - `initFromSplicedAudioFile`（:218）—— `FileSource` 的默认淡入淡出 + 拼接所有周期成表；
    - `initFromVocodedAudioFile`（:241）—— 声码器式（`detectPitch` + `FadeStyle::kWaveBlend` +
      `PhaseStyle::kVocode`）；
    - `initFromPitchedAudioFile`（:266）—— 单周期按音高铺满表；
    - 共用的 `FileSource`（`src/common/wavetable/file_source.cpp`，400 行 + 174 行头）：`loadBuffer`、
      `detectPitch`（自相关/FFT 基音检测）、`detectWaveEditTable`、`getSamplesNeeded`、几种
      `FadeStyle`/`PhaseStyle`、`removeDrift`。
  - `initFromAudioFile` 开头 `getFirstNonZeroSample` 跳过静音头。
- 加载后 `initFromAudioFile` 做的事：`clear()` → 建一个 `WavetableGroup` + `FileSource` → 往 `FileSource`
  插两个关键帧（position 0 与 0/256）→ `addGroup` → `render()`。

### 建议做法

1. 在 `crates/audio/src/vital/wavetable_creator.rs` 加 `FileSource` 的 Rust 端口（或最小可用的子集：
   `load_buffer(samples, sample_rate)` → 周期检测 → 每个关键帧帧合成；`detect_pitch` 用 FFT 峰值或自相关）。
2. `WavetableCreator::init_from_audio_file(&mut self, buffer: &[f32], sample_rate: f32, style: AudioFileLoadStyle)`：
   按上文的三种加载方式，把生成的周期作为 `WaveSource` 的 keyframe 插入（`WaveSource` 的 `insert_keyframe`
   存 `WaveFrame`），之后 `render_all()`。
3. 三种加载方式可先做 `Spliced`（最简单：按窗口切周期），`Pitched`/`Vocoded` 复用同一 `detect_pitch`。
4. 测试：合成一段 220 Hz 正弦 PCM 给 `init_from_audio_file`，断言渲染出的表在基频处有能量、没有 NaN；
   另一种加载方式结果不同。别把 `spliced` 的预期写死成某个神奇数字，用定性断言（频谱峰、能量、有限性）。

### 注意

- 所有新状态要能让 `state_to_json` / `json_to_state` 往返（或明确在 JSON 之外，文档写清楚）。
- `WavetableCreator` 是编辑器侧的，可以在非音频线程分配（`WavetableCreator` 文档已有这个前提）。
- 面板用户操作入口：目前 `src/panels` 还没有"波表编辑"页；文件选择可以走已有的 sample 选择/文件对话框
  路径（参考 `src/panels` 中其它模块对文件的选择方式）。

---

## 第 2 块：keyframe 拖拽图 UI

### 现状 / 可用件

- 面板框架：`src/panels/mod.rs` 的 `Widget` 枚举（`Widget::Display` 是"模块自绘的显示"）、`Leaf::draw:
  Option<Draw>`（`src/panels/mod.rs:304`，`Draw` 类型在 :395）：
  ```rust
  pub type Draw =
      fn(&mut Ui, &UiCtx, Id, Rect, &mut ModuleInstance, &mut PanelState, Color32) -> Vec<usize>;
  ```
  返回被改动的参数下标。`src/panels/build.rs:248` 的 `Part::draw(f)` 绑定它。现成例子：
  `src/panels/fx/analyzer.rs`（频谱/graph 的书写），`src/panels/inst/*.rs`（面板树与 `REFERENCE` 校验）。
- 编辑器用的数据层：
  - `WavetableCreator`（`crates/audio/src/vital/wavetable_creator.rs`）：`add_source`/`add_warp`/`add_fold`/
    `add_window`/`add_slew`、`render_all()`、`state_to_json`（:488）/ `json_to_state`（:586）。JSON 里
    source 关键帧的 `samples` 和 `spectrum` 都是 `f32::to_bits()` 的整数数组（保证逐位往返）—— UI 读
    `state_to_json` 或直接读 `WaveSource` 的 `keyframes` 都行。
  - 面板参数与 7 页面板在 `src/panels/inst/vital.rs`（OSC/FILTER/ENV/LFO/MORPH/MATRIX/VOICE），模块 ID 1010。
  - 合成器侧 `crates/audio/src/vital_synth.rs`：`VitalSynth::new`（:345）用
    `WavetableCreator::new(257); init_predefined_waves(); into_wavetable()` 建表；`set_morph`（:394）
    通过 `morph_target`/`stored_frame` 缓存每个索引的原始帧。要接用户编辑后的表，需要给 `VitalSynth` 加
    一个"换表"入口（并清掉/重建 `morph_target`、`stored_frame` 缓存），因为 `set_morph` 的原始帧是在第一次
    变形时捕获的。

### 建议做法

1. 给波表编辑器加一个面板（新的 tab 或新模块页面）：用一个 `Widget::Display` 画"当前帧波形"，关键帧
   用竖向标记/圆点显示，`Draw` 里按指针位置拖动改关键帧的 `position` 与帧内容——但注意 `Draw` 只能通过
   `ModuleInstance` 的参数改动影响音频；波表数据不是参数。两条路：
   a. 把编辑器状态放进一个模块的 settings（`PanelState` / `ModuleInstance` 可通过 `Leaf` 的 param 或
      setting 绑定），或者
   b. 通过一个"编辑动作"把生成的表内容写进一个隐藏/专用参数体系，再由 `VitalSynth` 读取；
   最简单的落地：把波表当作 256 帧 × 2048 采样的编辑对象存在模块里，`Draw` 里读写它；音频侧只要
   在 `VitalSynth` 加一个 `set_wavetable(Wavetable)`（或 `dirty` 标志重建表）即可。
2. 关键帧拖动：位置限制在 0..256，帧之间保持 `WaveSource::set_interpolation` 的插值语义；用现有的
   `WaveFrame`/`predefined` 预览。
3. 选帧：可以复用面板里的 `knob`/`spinner` 选择"当前帧索引"，或画在 `Display` 内。
4. 序列化：保存/加载直接走 `state_to_json` / `json_to_state`，这是已经完成并测试过的。
5. 测试：面板参考校验（`src/panels/tests/reference.rs` 的 `REFERENCE` 必须与面板树完全一致；
   改面板后跑 `cargo test --lib -- panels::tests::reference`）。`Draw` 的纯函数行为单测（给定拖动位置 →
   关键帧新位置、波形不变）。

### 注意

- 面板校验：每个叶子控件必须在 `REFERENCE` 里；`Display` 的 label 规则见 `src/panels/tests/mod.rs` 的
  `check`；`Widget::XyPad`/`Draw` 已有先例可抄。
- `VitalSynth` 的 `table` 是 `Wavetable`（`crates/audio/src/vital/wavetable.rs`，含 `rebuild_spectra`、
  `set_frame`、`post_process`）；替换表后必须保证频谱已重建（`set_morph` 的 `skew` 读相邻帧频谱）。
- 官方 C++ 里 keyframe 图是 `Wavetable3D`/`WaveSourceEditor` 等组件；Rust 侧面板框架没有 3D/图形
  控件，`Display` + `Draw` 是这里的对应物。
