# 用户手册生成流水线（`crates/guide`）

> 面向维护者。回答三个问题：**为什么这么做**、**怎么重新生成**、**界面改了要改哪里**。

## 1. 一句话

用户手册（[`docs/guides/user-manual.md`](../guides/user-manual.md)）与其中的界面图
（`docs/guides/images/*.svg`）**全部由代码生成**：

```bash
cargo run -p menghunote-guide            # 重新生成（写文件）
cargo run -p menghunote-guide -- --check # CI：只校验是否最新（过期返回 1）
```

产物是**纯矢量 SVG**：几十 KB、可缩放、可搜索、diff 友好，任何机器上逐字节一致。

## 2. 为什么不是"headless 截真实窗口"

最初的设想是"headless 跑一遍界面，截图存 SVG"。**当前 GPUI 版本做不到**，原因有三条，
都在依赖源码里核实过：

| 障碍 | 事实 | 出处 |
| --- | --- | --- |
| 文字没有宽度 | headless 测试平台默认用 `NoopTextSystem`，所有字形 advance = 0，排版退化 | `gpui-pre-0.3.15/src/platform/test/platform.rs:133-140` |
| 没有离屏渲染 | `PlatformWindow::render_to_image` 默认直接 `bail!`；只有 Windows(DirectX) / macOS(Metal) 实现，Linux 没有 | `gpui-pre-0.3.15/src/platform.rs:1548`、`gpui-pre-windows-0.3.15/src/window.rs:1045` |
| 场景拿不到 | `Scene` 是 `pub(crate)`；公开的只有 `painted_quads()` / `painted_underlines()`，**不含文字内容** | `gpui-pre-0.3.15/src/window.rs:3286-3296` |

也就是说：headless 能算**布局**，但拿不到**像素**，更拿不到"文字画在哪"。
真截图只能上真机（Windows + 真实窗口 + 外部截屏），那样既有平台依赖、又会因为
字体/DPI/窗口管理产生**不可复现**的产物，`--check` 就失去意义。

## 3. 采用的方案：界面用代码画

```
crates/guide
├─ src/tokens.rs      调色板（浅/深）+ 版式度量（镜像 app 的真实常量）
├─ src/scene.rs       场景图：Rect / Text / Line / Path / Circle / Group / Clip
├─ src/svg.rs         场景图 → SVG（确定性序列化）
├─ src/text.rs        字宽表 + 断行 + 截断（不依赖字体，见 §6）
├─ src/icons.rs       24×24 描边图标
├─ src/annotate.rs    页边留白 + 编号徽标 + 引线 + 高亮框
├─ src/labels.rs      界面文案（全部走 menghunote-i18n）
├─ src/screens/       各张界面图（shell / document / overlays）
└─ src/manual.rs      章节结构 + Markdown 组装
```

三根"防漂移"的柱子：

1. **颜色**：`tokens.rs` 镜像 `crates/app/src/theme.rs` 的语义 token；
2. **尺寸**：`tokens.rs` 镜像 `shell.rs` / `editor/theme.rs` 的版式常量；
3. **文案**：`labels.rs` 直接调用 `menghunote_i18n::t(key)`，不抄字符串。

`crates/app/tests/guide_contract.rs` 用**真实主题**和**真实 headless 布局**逐项对账：

```bash
cargo test -p menghunote-app --test guide_contract
```

- 每个 token 与 `light_theme()/dark_theme()` **逐色相等**；
- 侧栏宽 220 / ribbon 宽 44 / 笔记头 93 / 底栏 24 / 行高 24 / 动作行按钮 22
  与 `debug_bounds` 量到的真实值相等；
- 演示数据标题与 `dev_vault` 的 `DEMO_*` 常量相等；
- 每张图的编号标注数量与手册图注条数相等。

任何一项变红 = **界面改了，手册没跟上**。修法只有两种：改 `tokens.rs` 对齐新值，
或者把界面改回去；**不要**放宽断言。

## 4. 重新生成

```bash
# 1) 生成（浅色，默认）
cargo run -p menghunote-guide

# 2) 同时导出 2x PNG（贴 Word/PPT 用；需要 png feature）
cargo run -p menghunote-guide --features png -- --png

# 3) 深色图（写到 docs/guides/images/dark/，手册正文仍引用浅色）
cargo run -p menghunote-guide -- --theme dark

# 4) 只校验（CI）
cargo run -p menghunote-guide -- --check
```

`--check` 比较的是**生成结果与磁盘内容**，不是 git 状态；它不写文件，过期时打印
具体哪些文件不一致并以 1 退出。

## 5. 加一张图 / 加一步

1. 在 `src/screens/mod.rs` 的 `Figure` 里加一个变体，实现 `file()` / `title()` /
   `callouts()` / `window_scene()` 四处（编译器会盯着）；
2. 在 `src/screens/` 里写构建函数（主界面用 `shell::Shell`，覆盖层用 `overlays::*`）；
3. 在 `src/manual.rs` 的 `CHAPTERS` 里加一步，`figure` 指向新变体，`callouts`
   条数与 `Figure::callouts()` 对齐（测试会校验）；
4. `cargo run -p menghunote-guide` 重新生成。

**不要**手改 `docs/guides/user-manual.md` 或 `images/*.svg`：下次生成会被覆盖，
`--check` 也会红。

## 6. 已知限制

| 限制 | 说明 |
| --- | --- |
| 不是像素级截图 | 图是"按真实参数重画"的界面，不是渲染结果。字体渲染细节（字距、抗锯齿、emoji）与真机不同 |
| 字宽是估算 | `text.rs` 用 Arial 度量表 + CJK 1em 估算宽度，保证跨机器确定性；浏览器实际字体更宽时可能轻微溢出（文本框都留了余量） |
| 只画浅色/深色两套 | 自定义主题（P5 后置）不在覆盖范围 |
| 不覆盖全部界面 | 目前 11 张图覆盖主界面、侧栏、编辑器、搜索、图谱、设置、回收站、同步；Bases/画布/Mermaid/附件列表等还没画 |
| 无动画/交互 | 静态图，动态行为靠正文描述 |

## 7. 脱敏规则（手册会随仓库公开）

手册与 `images/*.svg` 是**公开产物**，演示数据里不允许出现任何真实部署信息：

| 类别 | 规则 | 现状 |
| --- | --- | --- |
| relay 地址 | 一律用 RFC 2606 的 `https://relay.example.com`，**禁止**写真实域名/IP | `overlays.rs` 里只有 `relay.example.com` |
| 安全指纹 | 打码成 `•••• •••• •••• 8A04` 这类形式 | 同步设置图 |
| 设备名 / 库名 | 通用词（「我的笔记库」「笔记本」），不含主机名/用户名/路径 | 全部图 |
| vault id / token | 不出现 | — |

守卫：`crates/guide/src/manual.rs` 的 `generated_content_only_uses_example_hosts`
会扫描**所有生成物**里的 `https://` 主机，出现非 `example.com` 直接失败；同时断言
同步图里必须出现打码指纹。真实部署信息只留在 ADR / 运维文档，不进用户手册。

## 8. 设计参数来源

实现时照抄的数值都来自两份只读调研（每行带 `文件:行号`）：

- [`docs/notes/guide-design/main-shell.md`](guide-design/main-shell.md)：主题 token、
  排版、主界面布局树、组件形状、快捷键；
- [`docs/notes/guide-design/overlays.md`](guide-design/overlays.md)：搜索、图谱、设置、
  回收站、模板、同步、历史、附件、导出等覆盖层。

界面改版后这两份文档可能过期，但**契约测试是权威**：测试红就说明数值变了。
