# 画布笔记（`.excalidraw`）+ Excalidraw 编辑器覆盖层

> 2026-11-19。范围：`crates/app` 的**第一方编入模块**（assets / drawing / shell /
> editor view / main）+ i18n 文案 + 文档/测试。
> **不改** `crates/storage` schema、`crates/sync`、`crates/relay`、`crates/excalidraw/src/**`
> 的 wire/协议/数据模型。本轮先以 `wip:` 提交，Windows 真机验收后再转正式。

## 1. 产品决定（已确认，勿改回去）

| 决定 | 含义 |
| --- | --- |
| **画布就是普通笔记** | 标题以 `.excalidraw` 结尾（**大小写不敏感**）即被识别；正文存 `.excalidraw` JSON 信封。**不新增** note kind / schema 列 / 同步消息——标题就是文件名语义。 |
| 打开画布 = 普通 `EditorView` + 覆盖层 | 仍创建现有 `EditorView`（正文是 JSON 文本），再在**编辑器内容区**叠一层 Excalidraw 覆盖层（侧栏可见）。编辑器/会话/同步/物化全部复用现有链路。 |
| 保存 = 整篇替换 | 把 `scene_json()` 一次性写回活动 `EditorView` 的源文（一条 replace-all 编辑 / 一个撤销组），然后关闭覆盖层。 |
| 取消 = 丢弃覆盖层 | 正文一个字节都不动；关闭后显示**占位页**，绝不把 JSON 源码铺到编辑区。 |
| 不做 Markdown 嵌入 | `![[xxx.excalidraw]]` 嵌入预览**本轮不做**（后续切片）。 |
| 真实第三方插件运行时仍不存在 | 这是**第一方编入模块**；可在设置插件页展示，但本轮不强制加开关。 |

## 2. 模块与依赖

| 文件 | 职责 |
| --- | --- |
| `crates/app/src/assets.rs` | `AppAssets`：`gpui_excalidraw::ui::icons::IconAssets` 叠在 `gpui::assets::Assets` 之上（两套嵌入式资源共存）。 |
| `crates/app/src/drawing.rs` | `is_drawing_title` / `display_title` / `DrawingSession` / `DrawingOverlay` / `DrawingOverlayEvent`。 |
| `crates/app/src/shell.rs` | `AppShell.drawing` 字段、`open_entry`/`create_drawing`/`save_drawing_overlay`/`close_drawing_overlay`、根层覆盖层。 |
| `crates/app/src/editor/view.rs` | `EditorView::replace_source_text`（整篇替换，走现有 `insert_text`）。 |
| `crates/app/src/main.rs` | 三条启动路径统一 `gpui::platform::application().with_assets(AppAssets)` + `gpui_excalidraw::register_hand_drawn_fonts(cx)`。 |
| `crates/app/src/ui_text.rs` + `crates/i18n/**` | 固定文案（`drawing.*` / `sidebar.new_drawing`），中英双语。 |

依赖：`crates/app` 新增 `gpui-excalidraw = { path = "../excalidraw" }`（默认 feature）。
vendor 自己精确 pin `gpui-kit = 1.0.0`（2026-12-15 升级；此前为 0.13.0），与仓库基线一致，**不引入新的版本解算**；
三种构建（默认 / `--features dev-sync` / `--no-default-features`）都编进来。

## 3. 识别与命名

```rust
pub const DRAWING_SUFFIX: &str = ".excalidraw";
pub fn is_drawing_title(title: &str) -> bool;   // 后缀，大小写不敏感
pub fn display_title(title: &str) -> &str;      // 当前保留原样（含后缀）
```

- `未命名画布.excalidraw` / `未命名画布.EXCALIDRAW` / `.excalidraw` 都算画布；
- `未命名画布.excalidraw.md` / `excalidraw` / 空串都不算；
- 侧栏「画布」新建的默认标题是 `未命名画布.excalidraw`，重名时**把序号插在后缀之前**
  （`未命名画布 2.excalidraw`）——不能直接用 `unique_title`（它把序号追加到末尾，
  会得到 `未命名画布.excalidraw 2`，那样就不再被识别为画布）。

## 4. 保存语义（硬约束）

1. 覆盖层打开时把活动 `EditorView` 的 `source_text()` 交给 `DrawingSession`：
   - 合法 JSON → 加载场景；
   - 空串 / 纯空白 / 非 JSON / 结构不合法 → **回退空场景**（不 panic、不弹错）；
   - 基准取**规范化后**的 JSON（否则"打开即脏"）。
2. 「保存并关闭」：
   - `overlay.read(cx).scene_json()` → `EditorView::replace_source_text(&json, cx)`；
   - `replace_source_text` 先把选区设成整篇（`0..source_scalar_len`，**scalar** 坐标），
     再走 `insert_text` → `compose_replace_selection`：一次 `EditRequest` = 一个撤销组，
     同步 outbox / B 物化 / 资产引用对账全部沿用现有链路；
   - 成功 → 关闭覆盖层 + 提示「画布已保存」；
   - 失败（序列化失败 / 编辑器拒绝）→ **只提示、不关闭**（用户可重试）。
3. 「关闭（不保存）」：丢弃覆盖层，正文零变化。
4. `Esc` / 点外部**不**关闭覆盖层（避免误丢画布改动），必须点按钮。
5. **跟随外部更新刷新（2026-12-02，真机反馈「笔记不重开就不更新」）**：覆盖层打开
   时每 500ms 跟踪一拍，正文被外部（远端 adopt / 其它写入）改过时把新正文读回：
   覆盖层**干净** → 重载场景（保留本机缩放/滚动/主题），另一台设备保存后的内容
   直接出现在打开的画布上，不用重开笔记；覆盖层**有未保存改动** → 保留本机笔迹
   并提示一次冲突（`drawing.remote_conflict`），后台刷新暂停，用户手动
   「保存并关闭」时才以本机为准覆盖远端。
   **不做定时自动保存**（2026-12-02 用户决定）：写回正文只有「保存并关闭」/
   `Ctrl+S`/离开画布三条显式路径；画完停在画布界面时不会自动同步。

`dirty` 用 initial vs current 的**场景内容 JSON**比较（不依赖 vendor 内部状态）：
基线序列化时用默认 `appState`，所以**平移/缩放画布不算改动**——否则"拖着看了一圈"
就会被当成未保存改动，让另一台设备的远端更新被误判成冲突而停止刷新。

## 5. 覆盖层与其它模态

- 覆盖层挂在**编辑器内容区**，侧栏保持可见；vendor 的命中以 `canvas` 元素在
  窗口里的原点校正（`local_point`），绘制时再把原点加回 `Window::paint_*` 的窗口
  坐标（`paint_scroll_*`），所以内容区偏移不会造成“点哪画哪”错位；
- 保存/关闭动作放在 shell **底栏状态栏**，不再用右上角浮动 bar 遮挡 Excalidraw 工具栏；
- 画布支持**鼠标中键拖动平移**（与空格/抓手工具共用同一 pan 状态）；中键释放
  用窗口级 capture 监听兜底，即使指针已经拖到侧栏/状态栏也能停止；
- 绘图预览在**按下瞬间不套 100×100 默认尺寸**，只有真正“点击提交”才用默认尺寸，
  避免先闪一个大图形再缩成小图形；
- 抓手/选择/绘图工具分别显示系统手形、箭头、十字光标；中键拖动也显示手形。
  Windows 的 GPUI 后端目前只把 `PointingHand` 映射到 `IDC_HAND`，真正的
  open/closed 抓手需要自定义光标资源（后续再做）；
- 其它**全屏模态**（搜索 / 图谱 / 设置 / 模板选择器，通常由快捷键/环境触发）打开时覆盖层**让位**：
  实体保留（场景与撤销栈不丢）、只是不渲染——Excalidraw 编辑器每帧会自抢焦点，
  继续渲染会抢走设置页输入框/搜索框的焦点。关闭模态后自动回来；
- 切换笔记 / 重命名 / 删除时**关闭**覆盖层（丢弃未保存改动），避免 stale note。
- 关闭后编辑区显示 `drawing-placeholder`（标题 + 说明 + 「打开画布」`drawing-open`），
  不显示 JSON；点同一条笔记或「打开画布」重新进画布。
- 把当前活动笔记重命名为 `.excalidraw` 时立即重开画布（不闪 JSON 源码）。

## 5.1 左下角配置带 + “下一笔样式”面板（2026-12-01）

对齐上游新版 Excalidraw（参考用户在 Obsidian Excalidraw 里的截图）：

- **配置带在左下角**：主菜单（☰）、撤销/重做、缩放从左到右排成一行；
  属性/工具面板浮在配置带正上方（`bottom = 16 + 36 + 8`），不再从工具栏下沿展开。
- 菜单弹层从 ☰ **向上**展开；语言/首选项弹层贴在菜单右侧并与菜单底边对齐；
  颜色/字体弹层贴在属性面板右侧，同样与底边对齐；画布背景弹层贴在菜单弹层右侧。
- **无选区时**，画笔/矩形/菱形/椭圆/箭头/直线的“下一笔样式”面板包含：
  描边颜色（形状另有背景色与填充样式）、描边宽度、描边样式、粗糙度、透明度；
  画笔另有 **Pressure**（按运笔速度模拟线宽 / 等宽线条）。
- **面板默认收起，由底栏调色板按钮展开**（对齐上游/参考做法）：选中画笔/形状/
  线条工具时，底栏 ☰ 旁边出现调色板按钮 `tool-style-toggle`（展开时高亮）；
  点它展开/收起面板，面板自身**不带关闭按钮**。工具与已配置样式始终保留；
  面板展开时切换绘图工具，面板跟着换成新工具的选项（状态跨工具保留）。
- **画笔宽度 5 档：0.25 / 0.5 / 1 / 2 / 4**（0.25 约 1px 墨迹，适合手写批注）；
  形状/线条沿用 1/2/4。档位按钮自绘横线，粗细与档位一致。
- **Pressure 默认关闭**：开启后线宽随运笔速度快慢大幅变化，会把面板里选的粗细盖住
  （真机反馈“配置看着没效果”）；想要手写笔触的用户可自己打开。
- **预览与落笔同一条路径**：画的过程用与提交相同的 `streamline_points` +
  `free_draw_outline`（同一 Pressure 开关），不再出现“画的时候细、松手变粗”。
- 面板控件写入 `document.style`（对应上游的 `currentItemStyle`），下一次落笔由
  `current_style_options()` 带进新元素；有选区时仍显示选中元素面板，行为不变
  （选中 freedraw 元素时宽度同样给 5 档）。
- 切到绘图工具会**清空选区**，否则面板显示旧元素的样式（真机反馈：要的是下笔前调线宽）。
- 面板高度上限 = **画布内容区**高度 − 底带 − 工具栏下沿（用 `self.viewport`，
  不是整窗高度；否则嵌入笔记内容区时顶部会被裁掉）；内容超出时可滚动（600px 高的
  窗口放不下整套元素面板，底部行需滚动；滑块测试用 800×760）。
- 回归：`drawing_tools_open_a_style_panel_at_the_bottom_left`、
  `the_footer_style_toggle_opens_and_closes_the_tool_panel`、
  `the_main_menu_and_preferences_open_from_the_bottom_left`、
  `the_style_panel_anchors_to_the_embedded_canvas_not_the_window`（侧栏 264px +
  覆盖层，验证面板按内容区定位）；渲染层
  `constant_width_ink_follows_the_stroke_width_setting`（0.25 档约 1px、预览与
  落笔轮廓一致）。

## 6. 固定 selector（headless 断言用）

| selector | 含义 |
| --- | --- |
| `sidebar-new-drawing` | 侧栏「画布」按钮（新建 `.excalidraw` 笔记） |
| `drawing-overlay` | 覆盖层根（存在 = 打开；`debug_bounds` 为 `None` = 关闭） |
| `drawing-title` | 状态栏里的画布标题（`画布 · <标题>`） |
| `drawing-save` | 「保存并关闭」 |
| `drawing-close` | 「关闭（不保存）」 |
| `drawing-editor` | Excalidraw 编辑器容器（填满内容区） |
| `legend-stroke-width` / `legend-stroke-style` / `legend-sloppiness` | 绘图工具的“下一笔样式”面板分组 |
| `legend-pressure` / `pressure-simulated` / `pressure-constant` | 画笔压感模拟开关（默认关） |
| `width-hairline` / `width-slim` / `width-thin` / `width-bold` / `width-extra` | 宽度 5 档（画笔；形状只有后 3 档） |
| `tool-style-toggle` | 底栏调色板按钮：展开/收起“下一笔样式”面板（仅绘图工具出现） |
| `legend-fill` / `color-trigger-bg` | 仅形状工具出现的填充样式与背景色 |

## 7. 测试

| 层 | 用例 |
| --- | --- |
| 单测（`src/drawing.rs`） | `is_drawing_title` 大小写/边界；`display_title`；空/空白/损坏 JSON 回退空场景；合法 JSON roundtrip；`dirty` 跟随场景变化。 |
| headless（`tests/headless_excalidraw.rs`） | 新建画布 → 覆盖层出现（只占内容区，侧栏可见）；注入矩形 → 保存 → 活动 `EditorView` 源文变成合法 `.excalidraw` JSON；关闭不保存不改正文；重开画布读回场景；普通笔记不出现覆盖层；重名序号在后缀之前；关闭后显示占位页（不显示 JSON）、点「打开画布」重新渲染。 |
| 既有回归 | `cargo test -p menghunote-app`（默认 / `--features dev-sync`）、`cargo test -p gpui-excalidraw` 全绿。 |

## 8. 已知限制 / 未做项

- **手写笔（stylus）没有原生支持**：GPUI 目前只暴露鼠标事件（位置/按键/修饰键），
  没有压感、倾斜、橡皮擦或笔类型；Windows 平板的笔按鼠标处理，能画但**没有真压感**。
  自由笔的粗细变化来自 `simulate_pressure`（按速度模拟），不是硬件压力。
  要做真压感需要平台层接 `WM_POINTER` 并把压力/倾斜带进 GPUI 事件，属于后续平台切片。
  接入契约与触摸/笔仲裁见 [ADR 0034](../adr/0034-stylus-input-reservation.md)
  与 [`canvas-touch-input.md`](canvas-touch-input.md)（压感仍后置）。

- vendor 的 `viewport` 由窗口尺寸减去画布原点得到；首帧原点尚未建立时可能有一帧
  尺寸偏差，之后自动校正。
- `Window::paint_*` 用窗口坐标而不是元素局部坐标：命中扣原点、绘制加原点，两者必须
  成对，否则会整体平移一个侧栏宽度（Windows 真机已实测）。
- 元素级 `on_mouse_up` 只在 hitbox 仍悬停时触发；中键平移的释放改用
  `window.on_mouse_event` capture 监听，避免拖出画布后“松手还在平移”。
- headless 已有嵌套“侧栏 264px + 绝对覆盖层”的画布拖拽测试，验证命中会扣除
  内容区原点；真实“点哪画哪”仍需 Windows 真机验（DPI/原生窗口坐标）。
- **离开画布自动保存（2026-11-27，真机反馈修复）**：切换笔记 / 重命名当前画布 /
  删除活动笔记 / 关窗时，未提交的场景会先整篇写回正文再离开；写回失败则中止离开并
  保留覆盖层（与文档 flush 失败同一原则）。「关闭（不保存）」仍显式丢弃。
- **跟随远端刷新（2026-12-02，真机反馈「笔记不重开就不更新」）**：见 §4.5。
  只做**读**（覆盖层跟随新正文重载），不做定时自动保存；写回正文仍只有
  「保存并关闭」/`Ctrl+S`/离开画布三条显式路径（进程崩溃仍可能丢最后一笔）。
- **重命名联动改写内嵌（2026-11-27）**：画布笔记改名后，全库正文里的
  `![[旧名.excalidraw]]` / `.base` 嵌入自动改成新标题（活动笔记走活动 driver，
  其它笔记逐篇会话改写；保留路径前缀/别名）。此前只改 `[[wiki]]`，改名后旧嵌入
  会显示「画布笔记不存在」。
- **内嵌画布整行块 + 常驻放大（2026-11-27 真机反馈）**：内嵌画布块矩形铺满整行
  （预览图按比例靠左，`preview_rect`），右上角**常驻**「⤢ 放大」按钮（不依赖
  hover），不提供「编辑源码」。点预览打开目标画布；点整行右侧空白只选中块，
  不跳转、不落 caret（选中块时隐藏文本 caret，不再出现与块同高的竖线）。
- **重命名默认只选主名（2026-11-27）**：画布/`.base` 笔记的行内重命名默认选区
  不含 `.excalidraw` / `.base` 后缀，直接输入只替换主名；用户手动改后缀时**允许
  提交**，但提示「笔记类型可能随之改变」。不自动保留/补全后缀。
- **重命名时覆盖层让位（2026-11-27，真机反馈修复）**：画布打开时侧栏 F2/右键
  「重命名」（以及顶部标题重命名）会让覆盖层暂时不渲染，键盘焦点归行内输入框；
  否则 vendor 编辑器每帧自抢焦点，键入会全进画布、文件名改不了。改名提交/取消后
  覆盖层自动回来；重命名**当前画布**时先自动保存再改名。
- **`Ctrl/Cmd+S` 直接保存笔记正文（2026-11-27）**：覆盖层在**捕获阶段**先于
  vendor 拦截 `Ctrl/Cmd+S`，把场景 JSON 整篇写回活动编辑器，**保持覆盖层打开**
  并清除脏标记；不再弹 vendor 的「Save to…」文件对话框（那是导出场景文件）。
  写回失败仍保留覆盖层并提示，便于重试。
- Excalidraw 工具栏的「Save to…」菜单项仍是 vendor 的**导出到文件**，不写笔记
  正文；正文持久化由 `Ctrl+S`、底栏「保存并关闭」或上述离开自动保存负责。
- `![[xxx.excalidraw]]` 嵌入预览**已实现**（2026-11-19，见
  [`excalidraw-embed.md`](excalidraw-embed.md)）；新建画布的正文是空串（合法空场景），
  嵌入显示**空白画布预览**，不再误报「画布笔记不存在」。
- **内嵌预览跟随目标正文更新（2026-12-02，真机反馈）**：目标画布被保存（本机其它
  窗口 / 另一台设备同步回来）后，开着的嵌入页不必重开笔记——宿主订阅库的
  `BodyMaterialized` 事件（每 500ms 排空），命中活动笔记里嵌入的目标就
  `ImageService::invalidate` 对应 `drawing://<theme>/<target>`，下一帧重渲染；
  失效带代数，在途旧结果不会覆盖新图。细节见
  [`excalidraw-embed.md`](excalidraw-embed.md) §5.4。
- 画布笔记的**搜索/图谱**仍按普通笔记处理（正文是 JSON 源码，不做场景内检索）。
- Excalidraw 的**语言**跟随 vendor `Language::detect()`（`LANG`），**不**跟随应用
  `language.json`；主题跟随应用 `theme_id()`（浅色/深色）。
- **“下一笔样式”面板只覆盖画笔/形状/线条**：文本/框架/便签/图片工具没有工具面板
  （文本属性仍走选中元素面板）；形状面板不含圆角（`ElementStyle` 尚无 roundness）。
- **Pressure 只是速度模拟开关**：真实压感/倾斜仍未接入（ADR 0034 后置）；默认关闭
  （等宽），开启后按速度快慢变化；已有旧画布里的 `simulatePressure: true` 元素保持原样。
- 真实 Windows 真机（DPI/输入法/像素/左下角面板观感）未验。
