# ADR 0025：Excalidraw 画布笔记（`.excalidraw`）

- 状态：已接受（2026-11-19）；**画布笔记与 `![[...]]` 嵌入预览均已实现**（2026-11-19 后续切片；
  触摸/手写笔仲裁见 ADR 0034）；压感/倾斜/橡皮擦、文件导入/导出 UI 仍未做。
- 决策者：用户（产品取舍）+ Lead（落地方案）
- 相关：ADR 0001（SQLite 单库）、ADR 0019（Object Block）、ADR 0020（插件契约）

## 背景

用户希望在笔记里使用 Excalidraw 画布，并像 Obsidian 一样把画布当图片插入：

```md
![[流程图.excalidraw]]
```

外部实现 `gpui-excalidraw 0.1.9` 已 vendor 到 `crates/excalidraw`，并适配
`gpui-kit = "=1.0.0"`（2026-12-15 升级；当日之前为 `=0.13.0`）。当前插件 API 只有 manifest/host 契约，没有 UI/运行时；
因此本轮是**第一方编入模块**，不是第三方运行时插件。

## 选项

### A. SQLite 为真源 + `.excalidraw` 导入/导出

- 画布是普通笔记，标题以 `.excalidraw` 结尾；正文存 `.excalidraw` JSON。
- 不新增 schema / 同步消息；打开时在普通 `EditorView` 上叠 Excalidraw 编辑器。
- `.excalidraw` 文件只作为导入/导出格式。

代价：数据库是内部真源，用户不能直接编辑 vault 里的文件。

### B. `.excalidraw` 文件为真源

- vault 下放真实文件，SQLite 只做索引。
- 更符合文件直觉，但要新增文件监听、外部编辑冲突、文件同步/备份/GC 语义，
  与 ADR 0001「SQLite 单库」冲突。

## 决定

选 **A**。

- 画布笔记用**标题后缀**识别（大小写不敏感），不新增 `note_kind` 列。
- 正文就是 `.excalidraw` JSON 信封，同步/撤销/物化/搜索沿用普通笔记链路。
- 保存用「整篇替换」写回正文：一条 `EditRequest` = 一个撤销组，走现有同步 outbox。
- 编辑器是**内容区**覆盖层（侧栏保持可见）。vendor 的鼠标命中直接使用窗口
  坐标，因此在 `crates/excalidraw` 的 `canvas` paint 里记录画布原点，所有画布
  鼠标命中先减原点；不把覆盖层做成全窗口。
- 保存/关闭动作在 shell 底栏状态栏（不遮挡画布工具栏）；Esc/点外部不关闭，避免误丢。
- 本轮不做 `![[xxx.excalidraw]]` 嵌入预览；后续切片再做 Object Block 预览。

## 后果

- 不触碰 storage schema、sync/relay/wire；旧 vault 无需迁移。
- 画布正文是 JSON，搜索/图谱会按普通笔记索引，暂不做场景内检索。
- 文件真源、外部编辑、导入/导出 UI、Markdown 嵌入预览均后置。
- 升级 `gpui-kit` 时必须同步改 `crates/excalidraw/Cargo.toml` 的精确 pin，
  否则会出现两套 GPUI 类型。

> 实施记录（2026-11-28 同步）：画布笔记、`![[...]]` 嵌入预览、离开自动保存、触摸/手写笔仲裁
> 均已实现；压感/倾斜/橡皮擦、文件导入/导出 UI 仍未做。详见
> [`docs/notes/excalidraw.md`](../notes/excalidraw.md)、
> [`docs/notes/excalidraw-embed.md`](../notes/excalidraw-embed.md)、
> [`docs/notes/canvas-touch-input.md`](../notes/canvas-touch-input.md)。
>
> 实施记录（2026-12-01）：编辑器配置带移到左下角（主菜单/撤销重做/缩放同一行，
> 属性面板浮在其上）；无选区时画笔/形状/线条工具显示“下一笔样式”面板
> （线宽、颜色、填充、透明度、Pressure），写入 `document.style` 供下一次落笔使用。
> 面板默认收起，由底栏调色板按钮（`tool-style-toggle`，仅绘图工具出现）展开/收起、
> 面板自身不带关闭按钮；画笔线宽 5 档（0.25/0.5/1/2/4）；Pressure 默认关闭，
> 预览与落笔走同一条 freehand 轮廓，避免“速度盖住线宽”。
> 详见 [`docs/notes/excalidraw.md`](../notes/excalidraw.md) §5.1。
>
> 实施记录（2026-12-02，同步跟随）：另一台打开同一画布时，远端 adopt 只更新隐藏的
> `EditorView`，覆盖层是打开时的快照，必须重开笔记才看到新内容。现覆盖层打开期间
> 每 500ms 跟踪一拍：正文被外部改过时，干净则重载场景（保留本机视口/主题），脏则
> 保留本机并提示冲突。**不做定时自动保存**（用户决定）：写回正文仍只有
> 「保存并关闭」/`Ctrl+S`/离开画布三条显式路径。详见
> [`docs/notes/excalidraw.md`](../notes/excalidraw.md) §4.5。
>
> 同一记录（内嵌预览）：`![[x.excalidraw]]` 的预览图按合成 key 缓存在
> `ImageService`，目标正文更新后不会自动失效。现宿主订阅库的
> `BodyMaterialized` 事件（500ms 排空），命中活动笔记嵌入的目标就
> `ImageService::invalidate`（带失效代数），下一帧重渲染；不必重开笔记。详见
> [`docs/notes/excalidraw-embed.md`](../notes/excalidraw-embed.md) §5.4。
