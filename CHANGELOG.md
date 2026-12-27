# Changelog

本项目的所有重要变更均记录于此。格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.0.0/)，版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## [0.1.85] - 2026-12-27

### 新增
- **Windows 桌面宠物形态**：将 Windows 收起态由右侧黑色胶囊升级为全透明、可 2D 自由拖动的桌面宠物（默认位于工作区右下角），避免遮挡窗口顶部标题栏；支持透明区动态点击穿透、小 / 中 / 大（`76×76` / `96×96` / `120×120`）尺寸切换、边缘轻吸附开关、跨显示器与混合 DPI 拖拽，以及右键原生快捷菜单与系统托盘「重置宠物位置」。macOS 保持原有刘海形态与交互不变。
- **四象限自适应展开与状态角标**：面板根据宠物所在象限自动向屏幕内侧展开并限制在当前工作区内，展开限位不影响宠物保存坐标；保留「强制打断 / 仅通知」审批体验，并在宠物四角支持待审批数字角标（`99+`）、到期提醒铃铛角标、Hook 异常警示点，以及文件拖入靠近时的张嘴待喂与快速展开。

### 改进
- **Windows 展开 / 收起丝滑过渡**：改用单次 HWND 尺寸切换配合 GPU 驱动的 CSS 缩放形变，根据宠物在展开面板中的锚点坐标自然缩放展开与收回，消除原逐帧重设窗口区域引起的跳变与卡顿，并完整兼容「减少动态效果」。
- **设置页与持久化兼容**：新增 `windowsPetPosition`、`windowsPetSize` 与 `windowsPetSnapToEdge` 设置项并保持旧 `windowsEdgePosition` 字段反序列化兼容；隐藏 Windows 不适用的折叠浮岛专属选项。

### 修复
- **Windows 宠物交互与稳定性修复**：修复宠物态聚焦事件抢先展开导致无法弹出右键菜单及角标点击跳转错页的问题；修复「仅通知」模式下右上角待审批数字角标被隐藏的问题；修复启动或切换点击穿透后偶发丢失置顶状态的问题；修复展开态右键菜单被置顶面板遮挡的层级问题；修复开发环境 WebView2 偶发停在 `127.0.0.1` 连接失败页且无法自动重载的问题。

## [0.1.84] - 2026-12-25

### 新增
- **Antigravity 官方独立形象**：将原本复用 Gemini 四角星的 Antigravity 替换为官方 Google 拱形四色光晕标（`#3186FF` / `#00B95C` / `#FFE432` / `#FC413D`），使用纯径向渐变裁切实现（无模糊滤镜），并配备零重力悬浮编排；品牌视图保留四色光晕，会话行按会话色着染。
- **Atoll 空闲微动作与 Poke 互动**：空闲态新增 `wiggle`（果冻摇摆）与 `peek`（好奇探头）两种微动作（共 6 种：`yawn` / `stretch` / `look` / `hop` / `wiggle` / `peek`），并新增悬停微抬头与点击果冻弹跳 `poke` 互动（520ms，不阻止事件冒泡）。

### 改进
- **Atoll 形象与弹簧物理编排**：引入 `.atoll-interact-layer`、`.atoll-feed-pose` 与 `.atoll-eye-track` 三层变换隔离，统一使用 `--ease-apple-pop` / `--ease-apple-spring` 弹簧曲线，新增空闲呼吸感并优化待喂与互动时的叠加稳定性。
- **全套 9 大 Agent 角色动效升级**：为 Clawd 补齐主体 `body` 编排并解锁 Claude `downcast` 表情；Pi 拆分为三部件独立联动；DSH 补齐 `downcast` 表情并将主体移出缩放层；Gemini 多重 SMIL 动画收敛为单一连续轮廓；为全部角色补齐外围情绪装饰动画、地面阴影同步、悬停/按压弹簧回弹与紧凑态顶部留白，并统一 `.agent-mascot` 尺寸。
- **官网、README 与品牌资产全面升级至 v0.1.84**：官网与 README 全量同步至最新正式版能力（任务看板、工作日报、跨 Agent 交接、双轴弹簧物理、阅读面板高度记忆、严格离线模式与全部 9 大 Agent），移除过期的「开发版预览」说明；官网补充 Antigravity 独立渲染、Atoll 点击 Poke 互动与 3×3 均衡网格；重新导出包含全部 9 个 Agent 与完整道具姿态的 `docs/assets/` 品牌 PNG 资产。

### 修复
- **Atoll 动画细节修复**：重命名重复的 `@keyframes atoll-fishing-bob`（浮漂改为 `atoll-fishing-bobber-dip`）；将持续抖动的 `atoll-desk-shake` 替换为与打字节奏同步的 `atoll-coding-desk-rhythm`；多阶段眼睛切换改为 `steps(1, end)` 消除残影；修复 `mascots.css` 选择器末尾多余逗号缺陷；修复 `useAtollPhase` 在 `motionPaused` / `reducedMotion` 初始挂载时停在 `enter` 阶段导致道具透明的问题。

## [0.1.83] - 2026-12-22

### 修复
- 修复 macOS 首次设置「登录时启动」时开关可能变灰、无法点击的问题。还没有登录项记录时，现在可以直接开启。
- 修复通过自动更新安装后，应用签名不完整可能导致 macOS 拒绝登记登录项的问题。发布时会分别校验安装包中的应用和自动更新包中的应用。

### 改进
- 开启或关闭「登录时启动」后，Atoll 会重新读取系统状态。操作失败时显示原因，等待 macOS 授权时可直接打开系统设置，返回后自动刷新。

## [0.1.82] - 2026-12-22

### 新增
- 在顶栏打开**任务看板**，集中查看不同 Agent 的待审批、运行中、异常和已完成会话。回合摘要会显示耗时、Token、估算费用，以及工具返回的编辑文件和测试命令结果。
- **工作日报**汇总本地当天的项目用量，并列出本次启动后最近 200 个事件中的当日结束回合。支持手动复制。
- 支持会话重命名、独立草稿和**跨 Agent 交接**。交接时可编辑最近四条对话，再追加到目标草稿，由你确认发送。草稿仅在本次运行期间保留。
- 设置新增搜索和**更新说明**。当前版本说明可离线查看，检测到新版时也能查看新版说明。

### 改进
- 打开会话或子 Agent 聊天时，浮岛自动加高。可以选择三档高度、拖动底边调整，或双击底边恢复默认。返回首页后恢复原有尺寸。
- 聊天支持搜索已加载的消息、复制代码和回到最新。每次可向前加载 50 条，最多查看最近 300 条。翻看历史时会保留阅读位置。
- 审批卡片可按需展开最近三条对话。媒体设置支持调节封面不透明度和磨砂程度，也可选择纯黑背景或高对比度。

### 修复
- 提高浅色专辑封面下设置说明和辅助文字的对比度，避免窄窗口中 Agent 标签与 Token 计数重叠。
- 修复审批快捷键可能影响其他面板或跳过高风险确认的问题。严格离线时暂停手动和自动更新检查，手动检查或安装失败会显示提示。

## [0.1.81] - 2026-12-21

### 新增
- **可中断双轴弹簧物理动效**：引入原生双轴弹簧引擎与 Apple 风格过渡动效，支持浮岛尺寸与面板切换过程随时中断并自然衔接。
- **审批工作流增强**：支持批量放行安全请求、行内命令编辑（`updatedInput`）、Unified Diff 变更预览、高危命令二次确认、行内拒绝原因抽屉、等待计时、队列进度条与 15 分钟临时放行规则快捷入口。
- **规则引擎与项目信任门控**：支持规则 TTL 过期、4 套内置预设、纯本地规则测试器、JSON 导入/导出，以及基于纯 Rust SHA-256 哈希校验的 `.atoll/rules.json` 仓库规则（`Deny` 始终生效，`Allow` 需通过信任校验并受风险护栏约束）。
- **审批洞察与 Token 项目维度分析**：审批历史新增 KPI 统计条与 Top 5 一键规则推荐；Token 历史升级至 v3 支持按 Agent / 项目切换统计，新增每日预算 80% / 100% 预警与 60 秒滚动会话用量激增告警（5 分钟冷却）。
- **会话协作与专注计时**：新增回合摘要 Toast、非阻塞 Git 分支与未提交改动计数徽标、会话续聊（`claude --resume` / `codex exec resume` 与剪贴板回退）以及 25 / 45 / 60 分钟专注计时器。
- **严格离线模式与脱敏诊断包**：启用离线模式后统一拦截歌词、定价与自动更新网络请求；新增滚动脱敏日志与诊断包导出，移除旧调试模块。

### 改进
- **动画同步与界面打磨**：优化 CoreAnimation 同步、动画流畅度与布局细节，统一 `tokens` / `settings` / `chat` / `approval` / `sessions` / `reminders` / `history` / `heatmap` 样式（修复拒绝抽屉对称布局、自定义迷你开关与玻璃专注卡片、独立 Agent/项目切换行）。
- **架构精简与分包**：统一前后端 9 Agent 注册表，重型面板改用 `React.lazy` 按需加载并配置 Vite `manualChunks` 分包（主包缩减至约 587 kB / 183 kB gzip），CI 补充 `clippy -D warnings` 与 Windows `cargo test`。
- **可靠性与安全加固**：审批历史升级为 WAL 连接池并在损坏时自动备份；剪贴板历史过滤密码管理器/敏感文本并收紧 Unix 文件权限；完善风险规则（修复 `/dev/null` 误报、补充敏感路径）、Unicode/Windows 路径通配、原子写入 `bridge.json` 及常量时间本地鉴权。

### 修复
- **macOS 会话跳转终端与桌面端应用**：打包环境下改用 `/usr/sbin/lsof`、`/bin/ps`、`/usr/bin/open`、`/usr/bin/osascript` 绝对路径，扩展 Ghostty、iTerm2、Warp、WezTerm、Cursor、Antigravity 等终端与 IDE 进程识别，新增 `Open Antigravity` 标签与智能终端/桌面端回退路由，并修复点击跳转按钮时外点收起拦截事件的问题。

## [0.1.80] - 2026-12-09

### 修复
- **Antigravity 重复审批**。Antigravity App 和 CLI 按自身权限设置处理审批，Auto 模式下获准的命令可以直接运行。升级时自动移除 Atoll 安装的旧审批 Hook，Atoll 继续显示会话状态、聊天记录和 Token 用量。

## [0.1.79] - 2026-12-02

### 修复
- **macOS 审批后焦点恢复闪退**：将 `NSApplication` 失活与先前前台应用的 `NSRunningApplication` 焦点恢复统一调度到 macOS 主线程同步执行，修复在通知模式或回落失活路径下点击 Antigravity 等审批按钮时因后台线程触发 `NSWMWindowCoordinator` 断言导致闪退的问题。

## [0.1.78] - 2026-12-02

### 改进
- **Token 活动**。热力图按每天各 Agent 的用量比例混色，用亮度表示总量。环形图显示用量合计，切换日期时平滑调整扇区。折线与渐变填充同步展开，动效遵循系统的减少动态效果设置。
- **用量筛选**。环形图默认显示最近 3 个月，支持自选日期范围。点击热力图中的某一天可查看当天有用量的 Agent，返回后恢复原范围。Agent 较多时可滚动查看完整列表。

### 修复
- **Token 计数**。从 Antigravity App、Antigravity CLI 和 DeepSeek Harness v4 的本地会话日志读取用量，计入今日总量、会话用量和历史图表。DeepSeek Harness 同一次调用采用最终用量，重试单独计入。
- **英文菜单标题**。为左上角的完整标题预留空间，修复刘海屏上的文字截断。

## [0.1.77] - 2026-12-02

### 修复
- **Antigravity 聊天记录**。在 Atoll 打开 Antigravity App 或 `agy` 的会话，可查看最近 50 条用户和助手文本消息。详情打开时会自动刷新。
- **会话顶部按钮**。在刘海屏和普通屏上，将「打开终端／App」放到右侧，「返回」留在左侧。会话详情和子 Agent 页面均使用这一布局。

### 新增
- **DeepSeek Harness 聊天记录**。Web 和 Desktop 的已跟踪会话现在可以在 Atoll 查看最近 50 条本地文本消息，详情打开时会自动刷新。

## [0.1.76] - 2026-12-01

### 新增
- **Antigravity 接入预览（macOS）**。在 Agent 钩子设置安装一次，可接入 Antigravity App 和 `agy` 的本地会话，显示每轮状态，并为 Shell 命令和文件修改提供逐次审批。批准或等待 60 秒超时后，由 Antigravity 执行原生权限检查。两端已验证会话事件，真实工具审批仍待在 Google API 支持的地区完成端到端验证。

## [0.1.75] - 2026-11-06

### 新增
- **DeepSeek Harness 接入（M1）**：通过 Cordis 插件接入 Web / Desktop 审批和会话状态；离线时回退原生审批，并提供安装、卸载和连接验证。Token、聊天记录和子 Agent 支持留待后续版本。
- **Pi 接入**：在 `~/.pi/agent/extensions` 部署全局桥接扩展，通过 `tool_call` 拦截 bash / PowerShell / write / edit，审批卡与规则引擎和现有 Agent 共用；同步 Pi 会话、模型与 token 用量。Atoll 未运行时回落到 Pi 自带 TUI 确认，print/JSON 模式默认失败关闭；提供 `ATOLL_PI_FAIL_OPEN=1` 与 `ATOLL_PI_GATED_TOOLS` 环境变量。
- **Pi 形象**：使用官方珊瑚 / 蓝 / 黄三色拼块标，含完整待机、工作、通过、拒绝与休眠动作。

### 修复
- **Pi 回合状态与终端提示**：监听 Pi 的 `agent_end` 事件同步回合结束与累计用量，并使用 Pi 支持的 `hasUI` 判断显示终端状态；补充回归测试。

## [0.1.74] - 2026-10-13

### 改进
- **岛内 Atoll 形象大小**：围绕主体中心放大 20%，让它与其他 Agent 的视觉大小更接近；保持原有占位、布局和动画，适用于展开、折叠、微型和休眠状态。

## [0.1.73] - 2026-10-13

### 新增
- **Agent 专属部件动作**：六个形象分别使用眼睛与爪腿、花瓣与提示符、立方体与箭头、四个星尖、像素内块和 Z 字笔画表演。工作、待审批、通过、拒绝、回合结束与休眠具有不同的姿态、动作方向和部件先后关系；小剧场调用各形象自己的动作并保留身份颜色。
- **动作对照调试页**：`?preview=agents` 支持逐个播放、状态切换、慢放、省电和统一颜色对照；`&view=states` 并排展示同一形象的工作、待审批、通过与拒绝，附 14px / 18px 实际尺寸预览。

### 改进
- **小图标辨识度**：收紧 14–20px 品牌图形的视框，减少装饰预留空间；中等尺寸平滑恢复留白。通过探头、招手、蓄力雀跃和回撤表达状态，Gemini 使用连续轮廓变形避免星尖拼接缝，并适配 macOS WebKit 的动作重启。
- **真实事件驱动动作**：主 Agent 工作状态跟随实时回合事件，子 Agent 工作与完成状态使用实际记录；重复事件只重启动作层，保持 SVG 与部件稳定。

### 修复
- **审批反馈归属与复位**：通过和拒绝反馈仅通知对应会话及该品牌的汇总标签，其他会话不再串联庆祝；新的待审批请求优先，反馈具有独立到期时间，失败的审批操作不触发成功动作。
- **省电与减弱动态效果**：暂停常驻循环时仍允许短反馈和界面入场完成；进入减弱动态效果时取消动作并恢复原形，恢复后不重播已取消的反馈，避免残留变形或图标停留在透明起点。

## [0.1.72] - 2026-10-05

### 修复
- **折叠态 Session 图标偶发消失**：自动省电暂停入场动画时，新会话或小剧场结束后恢复的会话图标会停留在透明起点，需要展开再折叠才显示。省电状态下改为直接显示会话图标，保留常驻动画暂停与小剧场反馈；补充左右图标、新增与重新挂载场景的回归测试。

## [0.1.71] - 2026-10-03

### 新增
- **综合提醒**：独立提醒面板整合倒计时、一次事件、每天、工作日、每周与固定间隔重复；支持中英文时间表达、实时触发时间预览、日期时间表单和 5 / 15 / 25 / 60 分钟一键倒计时，无需接入 Agent。
- **提醒快捷入口与处理**：顶栏铃铛和可配置的 `Cmd/Ctrl+Alt+R` 全局快捷键；快捷键创建后收回浮岛并归还窗口焦点，鼠标创建保留列表。支持暂停、继续、编辑、删除、完成、延后 5 / 15 分钟和倒计时重新开始。
- **到期提示与折叠展示**：独立待处理徽标、最近提醒时间及数量；纳入浮岛宽度预算，拥挤时缩为图标与数量。系统通知、提示音及「仅通知」模式独立配置；自动卡片默认展示 8 秒，悬停或操作后保持展开，审批、拖拽与文本输入优先。

### 可靠性
- Rust 后台调度与独立 SQLite 数据库 `~/.atoll/reminders.db`，事务提交后同步界面；保存到期实例、提示标记和版本号，避免重启重复提示或旧响应覆盖新状态。
- 睡眠及重启集中补报，每条重复规则最多补报一次并推进到未来；暂停保存剩余时长，完成或延后当前实例不改变重复时间表。日历重复跟随当地时间，处理夏令时缺失及重复时刻。
- 无未来截止时间时等待状态变化，有提醒按最近截止时间等待并最多每 30 秒校准；已完成实例保留 30 天，待处理实例不会自动过期。存储失败保留输入，通知发送失败保留浮岛提醒并尝试应用内声音降级。

### 验证与文档
- 前端 526 项、Rust 392 项测试通过；完成前端构建、Windows 交叉编译检查和 macOS 调试包构建，隔离运行验证真实倒计时、启动补报、间隔推进与重启去重。
- 新增[提醒使用与验证说明](docs/reminders.md)。系统通知与声音、焦点、真实睡眠唤醒、物理刘海及多显示器仍需正式安装包实机验收。

## [0.1.70] - 2026-10-02

### 新增
- **自动省电**：默认 10 秒无浮岛交互后暂停装饰循环、彩蛋计时与数字动画；悬停、快捷键召回、文件拖拽和新审批恢复反馈。设置 → 岛屿外观 → 动效与省电可选择「始终完整动效」，设置持久化，审批沿用原通知模式。
- **真实事件接入验证**：区分配置已安装、等待真实事件与连接已验证，仅认可验证开始后的新事件；60 秒超时提示检查步骤与重试，重装重置状态。Cursor 确认观察连接，权限请求另行标记；修正内置 Node 运行时提示，中英文同步。
- **Agent 小剧场**：真实生命周期触发码字、子 Agent 入队与离场、当前回合结束互动，按空间最多展示三个 SVG 角色及 `+N`。单次 2.4 秒，不回放历史、不积压、不自动展开，审批与拖拽优先，支持减弱动态效果。

### 优化
- 音乐、封面与歌词共享媒体状态：macOS 使用现有适配器 stream，断流退避重连并共享轮询兜底；Windows 合并现有 SMTC 采样。所有媒体功能关闭后停止平台采样。
- 歌词按曲目本地缓存，切歌用曲目代次丢弃陈旧查询结果；按歌词行边界刷新，隐藏进度不再推动整个浮岛更新，减少无变化快照刷新。
- 增加 macOS 固定场景 CPU 对照脚本，要求内嵌前端构建，检查 WebKit 进程归属及媒体就绪状态；[结果与适用范围](docs/energy-benchmark.md)。

### 文档
- README 与官网增加开发版预览、真实连接验证步骤及 CPU 对照说明，明确现有 Release 安装包尚未包含本轮功能。

## [0.1.69] - 2026-10-02

### 修复
- **浮岛动画与会话导航稳定性加固**：将布局度量与呈现变更分离，抑制被取代的原生动画；收起时直接落到最新 compact 尺寸，会话与 Subagent 导航间保持展开宽度；面板与热力图渲染配合原生呈现就绪状态，支持运行时切换「减弱动态效果」；取消瞬态吉祥物与文件飞入动画；修正空闲音乐卡片对齐，并补充回归测试覆盖（前端 472 项测试通过）

### 文档
- **官网整体改版**：编辑式叙事布局（工作流 / 日常工具 / 接入 / 浮岛生活），新增交互式 hero 演示与「了解详情」展开卡；无障碍细节（移动菜单焦点管理、Escape 关闭、减弱动态适配、离屏暂停动画）；站点交互脚本独立为 `docs/js/site.js` 并新增 11 项 node:test 测试；接入 OpenCode 形象展示；README 补充刘海屏适配、秒薪计数器、蓝牙电量环与内置 Node 运行时说明

## [0.1.68] - 2026-09-30

### 修复
- **刘海 Mac 显示适配整体修复**（折叠态与刘海错位、展开态内容被摄像头模组遮挡）：
  - **展开态「贴顶+左右对称翼」布局，翼宽随内容自适应**：展开窗口（560pt）屏幕居中时刘海落在窗口正中，顶栏 tabs 与操作按钮直接流进刘海底下被物理遮挡。现按「窗口迁就内容」重排：前端实时测量顶栏内容（左翼 = logo + agent tabs 实宽，右翼 = token 计数器 + 5 个操作按钮实宽），经 `set_island_presentation` 新增的 `expanded_wing_left/right` 参数报给 Rust，Rust 取 **两翼对称值 = max(左翼需要, 右翼需要)**，展开窗口 = `刘海宽 + 2 × 翼` 且**严格屏幕居中**（各翼钳制 64–600pt，未测量前回退 300pt）——窗口中心恒在屏幕中心，展开/收起动画**零平移、纯对称生长**（两边缘等速向外），刘海列始终压在实体模组上；较宽一翼的富余是 tab 栏的生长余量（tabs 增多先填满本翼再触发加宽），agent tabs 超宽时在翼内滚动，`.more-menu` 下拉不再被任何 overflow 裁切；plan/settings（680pt）仍作为窗口下限
  - **展开翼测量三连修**（计数器遮挡 + 落定后第二段加宽同根因）：① 展开动画期间 chrome 未挂载，opening 阶段测量读到 ~0 并把展开打到过窄翼宽，落定后 chrome 挂载、计数器溢出翼下被遮挡——测量 effect 现仅于 expanded 阶段工作，展开目标直接使用上次实测翼宽；② `getBoundingClientRect` 会把 actions 集群的入场变换（scale 0.94→1）算进宽度导致测量偏小，改用 `offsetWidth`（布局宽度，与 transform 无关）；③ token 计数器以 `position: absolute; right: calc(100% + 5px)` 悬挂在操作簇盒外，测量此前完全没算它——现将其 `offsetWidth` + 5pt 间距计入右翼；④ 新增 ResizeObserver（计数器/操作簇/tab 栏）+ 落定事件复测，计数器走字变宽、tabs 增减时翼宽实时跟随，不再遮挡；翼宽持久化到 localStorage 并在启动时回种，重启后首次展开也是一步到位
  - **展开动画对称化**：刘海锚定展开的几何终点里左缘几乎不动（左翼内容 ≈ 折叠态左翼预算，实测左缘全程仅移动 ~2pt），旧插值让左缘把这点位移前置后长期静止，读起来像「只向右展开」。现把运动分解重排：宽度携带弹性缓动（大部分增长在前段）围绕窗口当前中心**对称向外爆发**，中心点改走对称 ease-in-out 滑向刘海锚位、尾段收敛——两边缘在整个动画里同步参与运动，终点仍精确落在刘海对齐位；收起方向镜像同理
  - **首次 agent logo 出现时折叠岛内容错位修复**：折叠态的呈现同步是「CSS 列宽即时生效、原生窗口 420ms 弹簧追赶」，dormant→compact 首次切换时 CSS 已切到三列网格（左翼 + 224pt 刘海列）而原生窗口还是 284pt 的 dormant 胶囊——网格溢出窗口、刘海列与实体模组错开 ~106pt，收尾才归位。现折叠**模式切换**（dormant ↔ compact ↔ micro）在刘海屏上改为 snap 同帧落地（CSS 与原生窗口同一帧变化，无错位窗口）；同模式的宽度微调保留平滑弹簧（瞬态偏移 ≤ 一个图标位）；非刘海屏无对齐约束、保留原有的平滑变形动画
  - **折叠胶囊两翼外边距加大**：刘海模式下翼内容与胶囊外缘几乎贴合（左翼 padding-left 为 0、右翼仅 8pt，宽度预算也只有 8pt）。新增 `COMPACT_NOTCH_OUTER_PADDING = 14`（刘海专用，无刘海保持 8pt 不变）：宽度预算（`computeCollapsedWindowWidth` / `computeCompactHeaderLayout` / `computeCompactLeftPaneWidth`）与 CSS 渲染（`--compact-outer-padding`）同源联动，窗口随外边距自动加宽、刘海对齐不受影响；顺带把 dormant 胶囊翼宽从 30pt 提到 42pt（`DORMANT_NOTCH_PADDING`），修掉 logo 尾部探进摄像头模组的几像素
  - **折叠胶囊宽度不再被 200pt 下限撑宽**：刘海宽度 = 辅助区间距 + 4pt 覆盖余量，旧逻辑对实测值也强制抬到 200pt 下限，窄刘海机型（如实测 112pt 间距被报告成 200pt）上黑色胶囊明显宽出实体刘海；200pt 现仅用于辅助区不可读的回退路径（新增 `NOTCH_WIDTH_SLOP` 常量，16" 实测机型 220→224pt 行为不变）
  - **形状脉冲不再破坏刘海对齐/顶出屏幕**：`pulse_island_shape` 旧逻辑横向居中扩展（刘海机上胶囊瞬间偏离摄像头模组）且纵向向上生长（顶边越出屏幕物理顶端进入不可见区，文件中转站吃/吐编排时肉眼可见）——锚点逻辑提取为纯函数 `pulse_target_position`：刘海+折叠态钉住左缘（右翼吸收宽度变化），顶边一律钉死，非刘海保持居中
  - **展开动画使用实时刘海数据**：`animate_island_window_mode` 旧逻辑在 home bounds 缺失时回退到"无刘海"默认值，展开窗口会少加 `extra_top` 摄像头模组补偿带导致内容被裁；现改用 AppState 中的实时刘海 metrics
  - **首帧水合竞态**：原生窗口在 setup 时已按刘海定型，但前端 CSS 变量要等 IPC 返回才就位，首帧会闪一帧未适配布局——`main.tsx` 现在先水合刘海 metrics 再 render（150ms 兜底防 IPC 异常拖住启动）
  - **显示器变化自愈**：新增 `NSApplicationDidChangeScreenParametersNotification` 监听（插拔显示器/改分辨率），刘海 metrics 变化即落库、广播 `notch-metrics-changed` 事件，前端刷新 CSS 变量并对折叠态 snap 重排（此前显示器变化后刘海参数一直过期到下次手动切换）
  - **NSScreen 匹配健壮化**：优先按显示器名（`localizedName`，与缩放系数无关）匹配、几何匹配作次选、窗口所在屏兜底；匹配失败不再静默降级为"无刘海"（那会让整个胶囊屏幕居中正好藏进刘海），现在会打 warning 日志，`ATOLL_DEBUG_NOTCH=1` 可输出候选屏与每次应用的窗口几何
- 新增 `scripts/calibrate_notch_metrics.py`：从截图量测本机摄像头模组的精确宽高与中心偏移（先退出 Atoll，在有录屏权限的终端运行），供上述常量按机型校准

## [0.1.67] - 2026-09-30

### 修复
- **更新检查/下载走系统代理**：tauri-plugin-updater 构建其内部 reqwest 0.13 时关闭了默认特性，丢掉了 reqwest 的 `system-proxy`（读取 macOS 系统代理 / Windows 注册表代理）能力，导致检查更新与下载安装包始终直连 GitHub——国内网络下检查 20 秒超时、下载极慢。现通过在 Cargo.toml 重新声明 reqwest 0.13（重命名条目、代码不引用）以 Cargo feature 合并补回 `system-proxy`，更新器恢复读取操作系统代理：FlClash/Surge 等开启「系统代理」后更新即走本地代理，未开系统代理的用户行为不变。新增依赖仅 macOS 的 system-configuration 与 Windows 的 windows-registry（均按 target 隔离，Linux 构建零影响）

## [0.1.66] - 2026-09-30

### 新增
- **内置 Node.js 运行时**：全新电脑（未装系统 Node.js）上安装 agent hooks 不再报 "Node.js not found"——Atoll 现自带一份 Node 22.23.3 LTS（macOS arm64 / Windows x64），随安装包分发。hook 安装时解析 Node 的优先级不变（登录 shell → PATH → Windows 硬编码路径），全部落空才回退内置运行时（macOS 取 `Atoll.app/Contents/Resources/node/bin/node`，Windows 取 `<安装目录>/node/node.exe`），老用户行为与已写入的 hook 配置完全不受影响。运行时由 `scripts/fetch-node-runtime.mjs` 在 CI 构建时从 nodejs.org 下载并校验官方 SHASUMS256 后解出单二进制（重复构建按版本 + 校验和幂等跳过），`build.rs` 为跨平台资源条目写 0 字节占位保证任意平台可构建；`resolve_node_executable` 仅接受非空文件，占位永远不会被误判为可用。代价：macOS DMG 约增大 35–40MB、Windows MSI 约增大 20MB。背景：Claude Code 原生安装器已不依赖系统 Node，"新电脑装了 Claude Code 但没有 Node" 已是常见环境，此前的 Node 强依赖把这类用户挡在 hook 安装门外

## [0.1.65] - 2026-09-24

### 新增
- **蓝牙设备电量环**：折叠浮岛右侧指标行为每台上报电量的设备显示一个圆形电量环（Canvas 绘制为 img 渲染），环内为设备类型图标（鼠标/键盘/触控板/耳机），弧线即电量——绿色正常、低于 40% 琥珀、达到提醒阈值转红；电量最低的设备排最前，悬停任一环可见该设备名称与电量。窗口宽度按设备数动态伸缩（`batteryRingsSlot`，封顶 4 环防异常数据撑爆胶囊）；有环时岛保持 compact 不进休眠。数据三层合并：system_profiler（Apple 外设与 AirPods 左右耳/仓）→ ioreg（Magic 系列）→ **GATT 直读标准电池服务（0x180F）**，后者专为 macOS 不上报电量的第三方 BLE 外设（游戏鼠标/键盘等）设计——首次使用触发一次系统蓝牙授权弹窗（`NSBluetoothAlwaysUsageDescription` 已声明），拒绝则本进程内静默降级；探测结果进程内共享（成功缓存 10 分钟、失败 2 分钟后自动重试），60 秒轮询仅在报告变化时推送。低电量提醒：设备跌破阈值发一次系统通知（恢复后重新武装，不重复轰炸），文案跟随通知语言设置。Settings → 蓝牙电量提供电量环开关、低电量提醒开关与阈值（10–30%）配置。已知边界：固件未实现标准电池服务的设备无法读出（任何软件无解）；个别设备（如 ROG AZOTH）GATT 服务发现偶发超时属间歇性，成功一次后缓存 10 分钟
- **秒薪计数器**：四个用量显示开关（折叠/展开计数器、设置徽标、热力图）新增"秒薪"模式——按本地零点起算，月薪 ÷（工作日 × 日时长 × 3600）逐秒累积当日在场收入，纯墙钟函数、不依赖 token 管线。Salary 设置卡提供月薪、每月工作日、日工作时长与货币符号（¥/$/€）配置，与其他显示偏好一同存 localStorage；展开态计数器带价签式货币前缀样式。`~/.atoll/salary_history.json` 按天记录观测到的当日收入（原子写入 + .bak、保留 365 天、同日取最大值合并），任一界面处于秒薪模式时前端每 30 秒上报一次；热力图页在秒薪模式下切换为每日收入统计、26 周网格与 30 天趋势（收入无按 agent 维度，环形图隐藏）

## [0.1.64] - 2026-09-23

### 新增
- **审批规则引擎**：新增 `~/.atoll/rules.json` 持久化的自动放行/拦截规则——按 Agent、工具名、命令模式（`*`/`?` 通配符，大小写不敏感）、项目路径（cwd 前缀）匹配，拦截规则优先于放行规则，同一决策内按列表顺序取首个命中；规则评估挂在 hook 阻断审批链路最前端（等待 UI 之前，零阻塞），命中即在审批历史落一条 `auto_approved` / `auto_denied` 记录（历史页新增对应筛选 pill 与徽章配色），detail 追加命中的规则名。Settings → Approval Rules 提供完整的规则管理（增删改、启停、上移/下移调优先级、命中次数与最近命中统计、两段式删除确认），并默认开启**风险命令保护**：前端 `riskAssess` 的 DANGER_PATTERNS 移植为 Rust `risk_patterns.rs`，开启时危险命令即使命中放行规则也回落人工审批。审批卡「Always」按钮新增 ▾ 作用域菜单——仅本会话（原行为不变）/ 本命令·本项目 / 本命令·全局 / 本项目全部命令，选择即创建规则并批准当前请求，等价规则自动去重。已知边界：Cursor 为 observer 模式不阻断、规则对其无效；Gemini 仅 shim 转发的副作用工具可被规则拦截
- **剪贴板 ↔ 文件中转站联动**：剪贴板历史每行新增"存入中转站"操作——文件清单暂存其引用路径；图片从可回收的 blob 存储转存到 `~/.atoll/station/`，引用在 24h 剪贴板过期后仍然有效；文本行逐行解析为真实路径暂存，无法解析时实体化为 .txt 文件；暂存成功回放吃入动画与 toast。中转侧行与多选工具新增"复制为路径"（换行拼接的路径文本，历史开启时回落为文本条目）；剪贴板设置提供可选的**自动暂存**（新复制的文件清单自动入站），剪贴板来源条目带"来自剪贴板"徽标保持来源可读

### 改进
- **文件中转站"岛即生物"重设计**：吃/吐表演不再接管面板——遮罩、logo 放大、接管退场全部移除，表演期间面板内容全程可见；吉祥物只用眼睛演（睁大看文件 → 看向肚子 → 满足眯眼 + 眼角星光，吐出时眯紧→瞪大），不再有嘴部与戏剧化动作。新增 WAAPI 文件飞行层：吸入从真实 drop 点错峰飞向角落吉祥物，飞行件放大到 22x26 并带冷色辉光、亮边、像素文字行与快速消散的像素拖尾，入嘴时弹出像素星光形成连吃节奏；吐出沿真实拖拽方向扇形飞出；飞行弧线统一向下且起终点钳制在岛界 12px 安全边距内，文件永不飞出屏幕造成"消失"错觉。第一枚文件命中时岛底光带从命中点扩散吞咽涟漪，配合原生窗口 +12pt 鼓起（Rust `pulse_island_shape`，spring 出 + cubic 回）；岛底光带按存量档位常驻亮起（is-stash-1/2/3）。拖文件悬停展开走 140ms 快速通道（`set_island_presentation` 新增 duration_ms）以抑制 macOS 顶边多桌面条触发；节奏全面提速——eat 900/1100/1350/1600ms、spit 700ms。`useStashTakeover` 重写为 `useStashChoreography`（islandShape.ts 果冻拍点编排器），demo 模式（`?demo=fileStation`）热键 1-4/s 可预览各反应

### 修复
- OpenCode 的 edit/write 工具入参键为 `path`（非 `file_path`），其审批标签此前不显示文件路径，现纳入 `command_label`/`detail_label` 归一化；各 Agent 载荷解析补充 `tool_name` 字段供规则匹配
- **审批历史可用性与离线审批**：历史视图复用设置 chrome 但 body 是 grid，而历史列表按 flex 列书写，矮面板下条目文字互相重叠、展开详情不可读——该视图 body 改为 flex 列，条目/加载更多/工具栏 flex-shrink:0（附 CSS 守卫测试）。Atoll 不在线时 hooks 静默回落到各 agent 自己的权限提示、审批从历史中彻底消失——hook 脚本现在把 PermissionRequest 事件落盘到 `~/.atoll/hook-spool`，Atoll 启动时按 spool 文件名幂等导入为 answered_elsewhere 条目（保留期与历史一致）。另修复：加载失败显示错误态与重试而非伪装成空列表；秒小数时间戳此前解析为 0 导致条目插入即被清理，`parse_iso_timestamp_secs` 改由 chrono 解析；数据库连接加 busy_timeout=5000；gemini/opencode 历史过滤器与 macOS hook 日志路径（`~/.atoll`）修正
- **hook 安装三连修**：OpenCode 安装校验要求部署的插件含 "atoll-opencode-bridge" 标记而出厂脚本没有，每次安装必然报"插件未正确保存"并留下半安装副本——补上标记、校验失败回滚副本、加守卫测试防回归；六个按 agent 的安装/卸载命令对 hook_trust_state 无锁读改写，UI 并发触发时只有最后写入者的 agent 幸存——加互斥锁串行化；一键安装/卸载全部用 Promise.all，单个 agent 失败掩盖其他成功并误报整体失败——改 allSettled 并列出失败 agent（新增 uninstallPartial 文案），按钮增加按 agent 的忙碌反馈（卸载此前无任何反馈）
- **hook 健康与在线状态即时刷新**：安装/卸载后立即广播的快照仍携带变更前的缓存状态（前端 prefer-ready 合并保留旧值，表现为按钮无响应、要等下一轮周期巡检才纠正）——广播前重读全部 agent 配置刷新缓存并同趟重算在线标志；`compute_listening_online` 此前只检查 claude/codex/cursor，只安装 zcode/gemini/opencode 时 logo 永远离线；卸载路径改为立即应用命令返回的权威状态，不再与缓存刷新线程竞速（表现为需要点两下）
- **歌词行切换对齐音频**：跑马灯此前直接用 ~1s 的后端采样挑行，人声唱完 0.5-1s 后才换行——改为播放期间从 receivedAt 插值（250ms tick，与进度条同方案）并加 150ms 前导（LYRICS_SYNC_LEAD_S）补偿采样延迟与淡入爬升
- **计划面板手动收起不再被顶开**：会话活跃时 ~2s 一次的快照刷新在任何请求挂起时都会重新展开岛，被手动收起的计划显示反复弹回——收起时闩锁挂起的计划请求 id，恰为这些请求挂起期间抑制快照驱动的展开；新请求 id 或非计划审批仍自动展开，全部落定后闩锁清除

## [0.1.63] - 2026-09-18

### 改进
- **前端 App.tsx 拆分**：从 2,711 行缩到 1,048 行的 hook 编排壳——`renderPanel()` 变为 `IslandPanelRouter` 组件（agent 菜单列表一并迁入），430 行 header JSX 变为 `IslandHeader` + `ArtworkBackdrop`，岛面 chrome 标志收敛为纯函数 `deriveIslandChromeFlags()`；状态/处理簇按既有模式抽成 `useSnapshotStream`、`useSessionActions`、`usePricingData`、`useAppSettings`、`useCompactLayout`、`useUsageSummary`、`useStashTakeover`、`useImeSync`、`useNativePresentationSync` 九个 hooks，持久化设置的一次性水合移入 `useAppSettings` 且启动时序不变，并清理约 220 个失效导入。402 个前端测试原样通过，`tsc --noEmit` 干净
- **Rust lib.rs 拆分**：从 6,829 行缩到 370 行只留 `run()`——63 个内联 Tauri 命令迁入 `commands/{snapshot,requests,media,settings_cmds,clipboard,history,file_station,pricing,system}.rs`，经 `commands/mod.rs` 再导出、`generate_handler!` 注册表保持不变；快照组装移入新 `snapshot.rs`、时间戳助手移入 `local_time.rs`、zcode 会话与 rollout 路径助手移入 `transcript_cache.rs`、窗口几何/光标/缓动助手移入 `window.rs`、`build_hook_status` 移入 `session.rs`；11 个内联测试模块迁为根级 `#[cfg(test)]` 文件（`core_tests` 按域再拆为 window/session/transcript_cache/token_usage/hooks_asset/settings/tray/monitors 测试文件，共享 `test_app_state` 助手留在 `core_tests.rs` 兼容既有导入），`cargo test` 数量与拆分前一致（309）
- **样式表拆分**：9.5k 行 `styles.css` 变为按原顺序 `@import` 15 个分节文件（`src/styles/`）的 barrel，产物 CSS 与拆分前逐字节一致（比对过打包产物）；读 CSS 的测试改经 `test-utils/stylesSource.ts` 解析 barrel
- **动效时长单一来源**：JS 编排计时器与 CSS 动画共享的时长只在 TS 常量（`atollTransitions` / `islandPresentation`）里定义，`animationTiming.ts` 启动时把 `--atoll-enter-ms`、`--atoll-exit-ms`、`--reaction-*-ms`、`--duration-expand`、`--panel-exit-ms`、`--resolve-feedback-ms` 注入 `:root`，所有耦合 CSS 规则改引变量，删除 tokens.css 里三处重复 token 与"保持同步"注释；同步测试端到端校验变量接线（规则必须引用变量、注册值必须等于 TS 常量、jsdom 验证注入生效、耦合规则出现硬编码字面量即构建失败）
- **全局 prefers-reduced-motion**：以标准全局规则取代手工维护的约 80 行选择器清单（旧清单在 258 个 keyframes 里漏掉大多数）——所有动画/过渡压到 1ms、单次运行、保留 fill 末态，新动画组件自动覆盖；歌词变暗为唯一显式例外。`prefersReducedMotion()` 抽到 `animationTiming.ts` 并新增 `motionDelay()`，`useAtollPhase` / `useFileStation` 在减弱动效时把编排计时器快进到 0，与 CSS 降级及 Rust 侧窗口吸附对齐
- **待审批徽标雷达纯合成器渲染**：审计全部 132 个无限 keyframes，唯一逐帧重绘的 `breathe`（每帧脉动 box-shadow spread，审批挂起时持续重绘）改为 `::after` 静态阴影 + 新 `breathe-ring` keyframe（transform + opacity）驱动，雷达效果完全上合成器；歌词跑马灯行加 `will-change` 提示。剩余宽高/位移过渡与原生窗口缩放编排耦合，属有意保留并在岛壳规则处注明，避免后续审计误报
- **README 翻新**：功能清单、Agent 支持列表、hook 注册说明、安装版本示例与项目结构块从 0.1.31 时代对齐到当前（文件中转站拖喂与分档吃相、OpenCode 第六 agent 插件桥接、双语 UI、多显示器驻留、可配置全局快捷键）；品牌资产经 `npm run export:brand` 重新生成，README 主图集齐六个 agent 吉祥物；"新功能预览"区以真实应用截图（Now Playing、滚动歌词、文件中转站投喂、剪贴板历史、hook 健康）取代手绘 SVG 示意，并收束为一张深色画布的 bento 风格 showcase 大图
- **杂项**：新增 `atoll-release` 项目 skill（发布清单与 `./scripts/release.sh` 一键发布工作流）

### 修复
- **收起态胶囊贴合真实刘海**：收起/休眠胶囊不再使用固定 36pt 常量，改为按实时刘海参数取尺寸——挡板高度跟随刘海屏相机凸台实际高度（无刘海屏为 32pt 的 `NOTCH_BAND_HEIGHT`），底部圆角用校准默认值 10pt（附 `scripts/calibrate_notch_radius.py` 逐机测量），展开过渡的圆角插值在刘海半径与命名常量 `EXPANDED_WINDOW_CORNER_RADIUS` 之间进行；紧凑 header 两侧翅膀按渲染宽度平衡（左 logo/监听器、右 token 计数器）而非按图标数，刘海避让网格把左栏钉在预算宽度上、间隔条始终落在凸台下方，翅膀内容超宽裁切不外溢；前端以 `collapsedBandHeight` / `collapsedCornerRadius` 镜像 Rust 助手并注入 `--compact-height` / `--collapsed-radius`；顺带移除每次构建都告警的未用 `VecDeque` 导入

## [0.1.62] - 2026-09-07

### 新增
- **文件中转站**：把文件拖到浮岛上即可"投喂"Atoll——文件拖近时岛自动展开并张嘴待喂，松手后按吃下后的存量分档播放吃掉动画（1–2 个小口吃、3–5 个大快朵颐、6–9 个吃撑冒汗、10+ 饱嗝特效），有存货时空闲形象常驻鼓肚、肚子随数量变大，吃/吐瞬间 logo 从左上角放大占满整岛再缩回原位。文件以引用方式记录（绝不移动、复制或删除原文件），原子写入 `~/.atoll/file_station.json`，上限 30 个、永不过期、按路径去重；原文件丢失后条目置灰仅可移除。新增中转站面板：搜索、`Cmd/Ctrl+点击` 多选、点击复制到剪贴板、在文件管理器中显示、逐条移除、两步确认清空；按住文件行拖出即发起原生拖拽，可直接拖进 Finder 等其他应用（点击复制始终兜底），拖出时播放吐出动画；超限淘汰最旧条目、跳过失效路径均有 toast 提示；展开态 header 常驻存量徽标；提供 `?demo=fileStation` 浏览器演示模式
- **OpenCode 接入**：新增第六个受支持的本地 agent——OpenCode 没有命令钩子管线，改为在其插件目录（`~/.config/opencode/plugins`）部署进程内桥接插件 `atoll-opencode-bridge.js`，把原生 `permission.asked` 总线事件转发给 Atoll 桥接、经 OpenCode 权限 API 回传决定，Atoll 不在线时 OpenCode 自己的 TUI 提示自动兜底；浮岛侧完整到位：Agent 标签/色调/辉光、取形官方字标的像素圆环 "o" 吉祥物（青色系、随心情变化）、Hook 设置卡片（中英文）与安装/卸载/批量安装流程、hook 健康分析与重信任提示全覆盖
- **指定显示器驻留**：多显示器接入时可在设置（仅多屏时显示）中选择浮岛固定驻留的显示器，按显示器名称匹配并持久化到 `~/.atoll/settings.json`；所选显示器缺席时自动回落主屏，切换偏好后浮岛立即吸附到新显示器并刷新刘海参数

### 改进
- **测试补强**：计划模式解析（命令检测、快照扫描、问题/退出分类、畸形输入容错）与 useApprovals 审批流（决定/总是批准、忙碌门控、队列清空收岛、键盘快捷键、justResolved 闪烁时序）全链路用例覆盖

### 修复
- **macOS 混合 DPI 多屏悬停检测**：`cursor_position` 按主屏缩放系数换算全局坐标，而 `outer_position` 使用窗口自身系数，岛驻留在低缩放系数显示器（如 2x Retina + 1x 外接屏）上时悬停命中测试永不匹配；改为直接用 `NSEvent mouseLocation` 与 `NSWindow frame` 比对
- **rm 分离短标志风险识别**：`rm -r -f`（空格分隔短标志）绕过组合标志危险模式、仅被判"谨慎"；补充两种 r/f 分离顺序的判定模式，并以覆盖危险/谨慎/安全用例、大小写、词边界、引号命令与会话心情派生的完整风险评估测试套件锁定

## [0.1.61] - 2026-09-02

### 新增
- **吉祥物彩蛋活动扩充**：空闲彩蛋池从 4 个扩到 10 个，新增钓鱼（静候-咬钩-起竿小鱼跃出）、观星（仰望-流星划过-许愿）、浇花（举壶浇水-嫩芽弹出-开心）、听歌（耳机随拍摇摆 + 副歌大音符）、掌机（屏内空战-激战-WIN-瘫坐），并把睡觉（浅睡-翻身-深睡）从离线态移入空闲池——离线态只保留灰化瘫倒；全部活动升级为多段式循环编排（打字-停顿思考、苦想-灵光-得意等）
- **状态切换过场反应**：应用状态跃迁时播放一次性反应——转离线时挣扎灰化瘫倒（collapse）、离线恢复时苏醒回色甩头（revive）、回到空闲时 ✓ 星火起跳（cheer），由新增的 `useAtollReaction` hook 驱动
- **品牌资产与官网**：README / 官网收录全部活动姿态一览图与 5 个 Agent 形象更新，`?export=brand` 实时播放、`&static=1` 定格预览面板；仓库收录 design/ 动画提案预览页

## [0.1.60] - 2026-09-01

### 修复
- **Agent hooks 安装**：table-driven 重构后 `atoll_events_json` 把每个事件写成单个 matcher 对象，upsert 因期望数组而整段跳过，安装写盘后校验失败并误报 `~/.claude/settings.json` 权限问题；已恢复为 matcher group 数组，Claude / Codex / ZCode / Gemini 一并修好

## [0.1.59] - 2026-08-31

### 改进
- **全面结构性重构（行为与界面不变）**：前端把约 6,600 行的 `App.tsx` 拆分为 18 个组件、9 个 hooks 与共享模块，2,351 行的 `App.test.tsx` 按域拆分为 8 个测试文件（52 个用例与断言全部保留，共享 mock 桥抽到 `src/test-utils/appTestBridge.ts`）；Rust 侧 `lib.rs`（约 15,300 行）相继拆出 state / settings / transcript_cache / tray / token_usage / monitors / window / session / hooks 模块，`hook_bridge` 拆为 7 个子模块；hook 安装 / 状态读取 / 卸载管线收敛为按 Agent 的配置表驱动（`AgentHookProfile`），hooks.rs 从约 2,900 行降到约 1,070 行并拆出部署物化 / Node 解析 / launcher 修复 / Agent 修复套件子模块，五个 Agent 的真实差异（Codex 桌面版 Node、ZCode enabled/events 嵌套、Gemini 毫秒超时与门控工具、Cursor 修复套件、Claude 竞品检测）逐字保留；五个 hook shim 脚本去重到共享运行时。全量测试基线不变：Rust 281 通过（6 忽略）/ 前端 275 通过 / hook shim 6 通过
- **CI**：新增 PR 门禁 workflow——前端 tsc + vitest、Rust fmt + test、Windows cargo check、hook shim node --test
- **杂项**：补 MIT LICENSE 与包元数据；官网补充全局快捷键功能卡并修正 Gemini 卡片形象；zcode token 测试夹具改为日期无关，避免跨日失效

## [0.1.58] - 2026-08-31

### 新增
- **审批历史**：权限请求持久化到本地 SQLite（`~/.atoll/approval_history.db`），重启不丢；新增历史视图，支持关键词 / 会话 / Agent / 结果多维搜索筛选、逐行展开完整命令与项目信息，一键导出 JSON / CSV 到 `~/Downloads` 并可在文件夹中显示；记录覆盖批准、拒绝、超时、在别处处理等全部结局，保留策略 5000 条 / 90 天自动清理
- **全局快捷键**：Settings → Shortcuts 可配置系统级快捷键——召回浮岛（默认 `Cmd/Ctrl+Shift+Space`）、批准（`Cmd/Ctrl+Shift+Y`）、拒绝（`Cmd/Ctrl+Shift+N`），与通知互补（听到提示音 → 热键直接批）；内置按键录制器改键、总开关一键停用，热键被其他应用占用时行内红字提示；召唤为切换语义：按一下展开并保持，再按一下收回
- **Gemini CLI 适配**：`BeforeTool` 阻断式审批——Shell / 写文件 / 网络抓取等有副作用的工具先经 Atoll 批准才执行，拒绝时模型直接收到阻断原因；只读工具不弹卡不阻塞；Atoll 未运行时 fail-open 回落 Gemini 自带权限流；Settings → Agent hooks 一键安装 / 卸载（写 `~/.gemini/settings.json`，保留用户其他 hooks），hook 健康检测覆盖 Gemini；需 API key 认证（免费档 Google 登录已由官方迁移至 Antigravity）
- **Windows Now Playing + 滚动歌词**：Windows 上经 SMTC（系统媒体传输控制）读取当前曲目、封面与播放进度，支持播放 / 暂停 / 上一首 / 下一首；LRCLIB 滚动歌词管线同步可用，行为与 macOS 一致
- **通知中心提醒**：新权限请求的提醒模式可在 Settings → Notifications 切换——默认**强制打断**（浮岛自动展开并置前，行为不变）；新增**仅通知**模式，不打断当前工作，改为发送系统通知（标题含 Agent 名，正文含命令摘要与项目目录，跟随界面语言），点击通知、Dock 图标或浮岛本体即展开到审批卡片；模式持久化于 `~/.atoll/settings.json`（`approvalNoticeMode`）

### 修复
- **全局快捷键召唤**：召唤热键原先复用通知点击路径，展开后随即被空闲自动收回逻辑拉回；改为切换语义，并抑制后续快照刷新触发的自动收回，按一下持续展开
- **ZCode 问答卡**：问题卡片的回答内容通过 agent 输入校验，避免被拒

### 改进
- **Gemini 官方形象**：吉祥物从复用 Clawd 换成官方四角星 spark（蓝→紫→玫红品牌渐变），支持会话配色与心情变化；Token 热力图 Agent 占比同步换用品牌色
- **官网**：补全 ZCode / 通知双模式 / 审批历史介绍与吉祥物动画，版本信息与支持列表对齐

## [0.1.56] - 2026-08-28

### 修复
- **Windows 构建**：剪贴板历史的文件/图片记录沿用了旧版 `windows` crate API（`DragQueryFileW` 四参数调用、`IsClipboardFormatAvailable().as_bool()`、`DROPFILES.fWide` 整型赋值、`BmpEncoder` 缺 `mut`），与工程锁定的 0.58 版不兼容，导致 v0.1.55 的 Windows 安装包构建失败；已全部适配 0.58 签名，并补上缺失的 `GetClipboardSequenceNumber` 导入与 `unsafe` 块

## [0.1.54] - 2026-08-27

### 修复
- **Now Playing 卡片 / 歌词跑马灯**：安装包遗漏 MediaRemote 适配器资源（`resources/media` 未加入 bundle），CI 构建的正式版取不到任何播放信息，两个功能开启后也不显示；已随 bundle 打包，安装版开箱即用

## [0.1.52] - 2026-08-25

### 修复
- **Agent hooks 安装**：安装源改为仓库/app bundle 脚本，忽略本地 0 字节落地文件，避免 `Cannot locate hook script: atoll-claude-hook.mjs`；Claude 与 Codex/Cursor 一样拷到稳定目录
- **Cursor 立方体描边**：改用 SVG `non-scaling-stroke`，修复 WKWebView 上 CSS filter 描边不生效
- **无刘海折叠岛间距**：去掉 280px 拉伸与 `space-evenly`，session 图标按内容紧排

### 改进
- **Codex 会话色**：不同对话的 Codex 花瓣按会话配色上色
- **30 日用量趋势图**：单调三次曲线、渐变填充与 hover 圆点

## [0.1.51] - 2026-08-21

### 改进
- **Agent 图标**：Codex / Cursor 改为官方品牌标（Codex 花瓣 `>_`、Cursor 2.5D 立方体），Claude 仍为像素 Clawd；同步更新 README 与官网预览

## [0.1.50] - 2026-08-19

### 改进
- **Agent mascot**：Cursor 改为带指针的正面像素方块，Codex 改为屏幕中央带 `>_` 表情的终端；与 Claude（Clawd）同一套像素语法但剪影不同，动画改为身体部件运动、影子钉地

### 修复
- **Compact session 图标**：刘海两侧 session 图标间距与对齐更均衡

## [0.1.49] - 2026-07-13

### 修复
- **Hooks 安装**：恢复 Windows `where.exe` 与 Unix `command -v` 静默探测 Node.js，修复 0.1.16/0.1.46 为消黑窗移除系统探测后 GUI 进程找不到 Node 的回归
- **macOS Release CI**：跳过不稳定的 Tauri `bundle_dmg.sh`，改为 ad-hoc 签名后用 `hdiutil` 生成 DMG

## [0.1.48] - 2026-07-13

### 新增
- **中英文切换**：设置页 Display 分区新增 English/中文 语言切换，主应用壳层 UI 支持全量中英双语，偏好持久化到 localStorage

### 修复
- **Windows Small folded island**：修复小折叠岛收起与 micro header 布局异常
- **设置/Token 子页**：首次打开设置或 Token 子页时同步原生窗口尺寸，避免展开尺寸不正确

## [0.1.47] - 2026-07-12

### 修复
- **Windows Small folded island**：修复有活跃 session 时 Atoll logo、绿色呼吸灯与 session 图标重叠；micro 宽度与 compact 宽度解耦，有 session 时自动加宽 micro 条
- **Windows 展开岛空闲文案**：居中显示 idle 文本

## [0.1.46] - 2026-07-10

### 改进
- **浮岛动效**：统一 motion 令牌，优化展开/收起、视图切换与审批反馈动画；展开面板增加环境光与轻量材质
- **Token 图表展开**：设置尺寸放大改用更稳的缓动，并延迟挂载热力图/图表，减少窗口放大卡顿

### 修复
- **审批 Tab 同步**：新审批到达时自动切换到对应 agent 标签
- **Cursor Subagent**：避免已完成/活跃 subagent 在会话列表中重复出现
- **Codex 审批阻塞**：即使 observer hook 超时，仍保持 PermissionRequest 阻塞，避免误放行
- **Hook Bridge**：加固 bridge 与 snapshot 快路径，降低卡顿与超时风险

## [0.1.45] - 2026-07-09

### 新增
- **定价目录**：远程定价目录 24h 缓存、合并 override 与 usage 发现模型；设置页可刷新目录、编辑单价、从列表隐藏/删除模型
- **用量与费用展示**：设置页接入 Display & pricing；热力图与展开计数器显示费用；Codex token 按当前模型归因
- **Plan 模式**：展开窗口尺寸增大，适配 plan mode 请求

### 修复
- **定价刷新**：目录刷新移至后台线程，避免阻塞 UI；刷新失败时展示错误状态
- **费用格式**：普通金额保留两位小数；热力图费用与展开计数器对齐
- **热力图布局**：agent donut 在卡片内居中，图例保持下方

## [0.1.44] - 2026-07-09

### 修复
- **Windows 岛启动可见性**：修复 Windows 上应用启动时岛窗口不可见或未能正确置顶的问题
- **Codex Stop 超时**：Codex/Claude observer hook 改为后台异步处理，并缩短 runner 请求超时，避免 `Stop` 事件阻塞 agent 30 秒

## [0.1.43] - 2026-07-09

### 修复
- **Cursor Hook 超时**：缩短 hook runner 请求超时（默认 1.2s）与 hooks.json 中 legacy 1800s 配置，启动时自动修复为 30s
- **Cursor Hook 阻塞**：lifecycle 事件改为后台异步处理，避免 observer hook 长时间占用 bridge 连接

### 改进
- **Cursor Hook 日志**：默认关闭成功路径日志，仅错误与 `ATOLL_CURSOR_HOOK_DEBUG=1` 时写入

## [0.1.42] - 2026-07-08

### 修复
- **Windows Codex/Claude 反复弹窗**：检测宿主进程时不再附带抢焦点副作用，避免 snapshot 刷新与 hook 请求周期性把 Codex/Claude 拉到前台
- **Windows 审批后重复启动**：审批完成后仅激活已有窗口，不再在找不到窗口时重新启动 Codex/Claude
- **Windows Claude 宿主识别**：补齐 Claude Desktop 检测，避免 Desktop 运行时被误判为 CLI

## [0.1.41] - 2026-07-08

### 修复
- **Windows micro 折叠岛宽度**：修复小巧模式下折叠岛宽度计算不正确的问题
- **Windows micro 折叠岛尺寸**：进一步缩小折叠岛默认尺寸与样式，减少屏幕占用

## [0.1.40] - 2026-07-08

### 新增
- **Windows 折叠岛尺寸**：设置中新增折叠岛大小选项（常规 / 小巧），偏好持久化到 localStorage

### 改进
- **官网**：更新首页文案与样式，展示 agent workflow 相关能力

## [0.1.39] - 2026-07-08

### 修复
- **Agent 使用中点击卡死**：修复运行中的 agent 产生 subagent 事件时，点击活跃会话、subagent 列表或归档 subagent 可能卡死的问题；后端缩短 `active_subagents` 锁持有时间，避免持锁读取 transcript、解析路径或更新 conversation map
- **Subagent 归档稳定性**：归档已完成 subagent 时仅隐藏已完成项，保留运行中的 sibling，并防止重复点击归档按钮触发并发请求

## [0.1.38] - 2026-07-06

### 修复
- **Windows Cursor Hook**：自动修复 legacy hook 命令与缺失事件，保留用户自定义 hook 配置
- **Cursor Token 计数**：lifecycle hook 已上报用量的会话不再从 `stop` 重复采集
- **Codex 会话详情**：修复 transcript 加载卡死；增量读取 transcript，避免每次全量扫描历史

## [0.1.37] - 2026-07-06

### 修复
- **Subagent 列表卡死**：进一步修复 subagent 列表展开/刷新时的 UI 冻结；后端 snapshot 增量合并 subagent 数据，前端减少全量重渲染
- **Hook 稳定性**：加固 hook bridge 与 runner 部署校验，限制 transcript 路径信任范围，启动时自动刷新过期的 hook 脚本与 bridge 模块
- **Cursor 会话详情**：已知 transcript 路径时直接加载 transcript，避免误走 session 解析；并发加载去重，减少重复请求
- **Cursor Token 计数**：扩展 token 字段别名解析；未安装 `afterAgentResponse` hook 时从 `stop` 回退采集用量
- **Cursor Hook 升级**：启动时自动补齐缺失的 lifecycle hooks（如 `afterAgentResponse`）
- **Windows micro 岛**：最后一个活跃会话消失后隐藏 listener dot，避免无会话时仍显示在线指示

### 改进
- **Release CI**：Release workflow 增加测试步骤，修复 `Fix-Atoll.command` shebang 与 release notes 截断问题

## [0.1.36] - 2026-07-06

### 修复
- **Subagent 列表卡死**：修复 subagent 列表展开/刷新时 UI 冻结的问题；后端 snapshot 构建改为增量合并 subagent 数据，前端避免全量重渲染

## [0.1.35] - 2026-07-03

### 修复
- **Token 计数膨胀**：修复重启或 transcript 重扫后今日 token 被重复累加（可膨胀至数十亿）的问题；Cursor `stop` 与 `afterAgentResponse` 双 hook 重复计数；启动时自动修复历史文件中已膨胀的 `usage` 记录
- **悬停崩溃/卡死**：修复 token 聚合逻辑引入的 `absolute_token_sessions` 死锁，鼠标移入岛时主线程冻结的问题
- **Token 计数偶发清零**：transcript 全量扫描改用 max 合并，token 历史文件原子写入并保留 `.bak` 备份，运行时 baseline 同步更新，热力图今日数据取 max，避免持久化总量被意外覆盖
- **Windows Hook 安装**：Codex / Cursor hook 改用 PowerShell 启动器与稳定部署目录，修复含空格或非 ASCII 用户路径下 cmd 解析失败；同步 Codex hook 缓存与 trust 状态，安装时 tolerate runner 文件锁定，并在 UI 中展示安装错误
- **Cursor agent tab 背景**：修复 expanded 顶栏中 Cursor agent 选中 tab 背景不可见的问题

## [0.1.34] - 2026-06-28

### 修复
- **Header dead agent logo**：修复某个 agent 的 hook 未正确安装、已卸载或 drift 后，顶栏 logo 不切换为对应 agent 死掉 mascot 的问题；通过 localStorage 记录用户曾配置的 agent，避免从未安装的其他 agent 误报断开

## [0.1.33] - 2026-06-26

### 修复
- **Windows 岛展开置顶**：修复 Windows 上岛从 micro/compact 展开为全面板时未保持在所有窗口最上方的问题。展开前重新应用 `WS_EX_TOPMOST`，避免无焦点窗口在大尺寸 resize/重定位过程中被其他窗口覆盖
- **Cursor 活跃会话显示回归**：修复 v0.1.32 导致 Win / Mac 上 Cursor 活跃会话无法正常显示的问题。`has_atoll_cursor_hooks` 改为只要求 v0.1.31 的 5 个核心事件（`preToolUse`/`postToolUse`/`stop`/`subagentStart`/`subagentStop`）即视为已安装，新增的 Composer lifecycle hooks 作为可选增强，不再让旧版 hooks 配置被误判为未安装而触发离线/断连状态
- **Windows micro 岛 hover 闪烁**：修复 hover 展开前岛先缩至 micro 再展开的闪烁问题；指针重新进入窗口时立即上报 cursor-over 并取消 pending shrink

## [0.1.32] - 2026-06-26

### 改进
- **Cursor Composer hooks**：注册 `beforeSubmitPrompt`、`afterAgentThought` 等 lifecycle 事件，覆盖 Agent / Ask 等模式下的会话活跃度与 thinking 阶段

### 修复
- **Cursor Ask 模式**：修复只读问答模式下 session 列表为空、token 计数器不可用的问题（依赖 `sessionStart` / `afterAgentResponse` 等 observer hooks，无需工具调用）
- **Windows WSL**：Hook bridge 增加备用 fallback 端口，改善 WSL 环境下连接失败

## [0.1.31] - 2026-06-26

### 新增
- **Cursor IDE 支持**：Hook 集成、像素风 Cursor mascot、会话 transcript 解析、Token 计数、subagent 追踪，以及顶栏 **Open Cursor** 一键跳回 IDE
- Cursor `preToolUse` 事件自动放行（Cursor 自带权限 UI，Atoll 负责会话追踪与用量统计）
- 解析 `workspace_roots`，准确识别 Cursor 会话工作区路径

### 改进
- 优化会话切换时的导航竞态
- Cursor mascot 在 compact / micro / expanded 各布局下与 Claude、Codex 尺寸对齐

### 修复
- **Windows 折叠态**：修复从 session 子视图点击 Open Cursor（及 Open Claude / Open Codex）后错误进入超级折叠态（micro）的问题
- **Cursor Token 计数**：修复应用重启后累积 token 不再增长的问题
- **Subagent 聊天记录**：修正 transcript 路径解析，加载失败时显示明确提示
- **Cursor 性能**：Hook 快照防抖与缓存，减少 IDE 卡顿

## [0.1.30] - 2026-06-25

### 修复
- **Token 持久化**：修复版本更新后累积 token 数被清零的问题；历史文件写入改用 component-wise max 合并策略，防止重启后空状态覆盖已有数据；同时增强反序列化容错，缺失字段不再导致整个历史文件丢失

## [0.1.29] - 2026-06-25

### 修复
- **开机自启动**：macOS 改用 SMAppService 注册登录项，修复重启后未自动启动的问题；自动清理旧 LaunchAgent 中指向 dev 二进制的不正确配置

## [0.1.28] - 2026-06-25

### 新增
- **开机自启动**：Settings → General 新增 Launch at login 开关，支持 macOS 与 Windows 登录后自动启动 Atoll

## [0.1.27] - 2026-06-25

### 新增
- **Subagent 列表视图**：会话内可查看全部 subagent，支持状态、时间与 last message 展示，点击进入详情
- **Subagent 显示上限与批量归档**：Settings 可调显示数量，会话行一键归档已完成 subagent

### 改进
- 优化会话列表中 subagent chips 与归档按钮排版，新增「查看全部」入口

### 修复
- 修复重启后每日 token 计数器未持久化的问题
- 修复大量 subagent 并发时界面卡顿冻结

## [0.1.26] - 2026-06-24

### 新增
- **Plan 模式**：支持 plan 审批流程、子 agent 生命周期与紧凑布局稳定性
- **Build 审批卡片**：展示 plan Markdown 预览

### 改进
- 优化 subagent UI 导航与身份样式

### 修复
- 修复从 session 子视图折叠（如点击 Open Claude、跳转浏览器）后折叠态宽度异常变窄
- 修复 plan 中 Reply freely 输入框点击后无法输入
- 修复折叠完成后 session 图标与 token 计数器被错误隐藏的问题

## [0.1.25] - 2026-06-24

### 新增
- **Token 热力图**：持久化每日 token 用量，支持从展开态计数器进入查看
- **Agent 占比饼图**与 **30 天趋势图**，展示各 agent 用量分布与近期走势

### 改进
- 无活跃会话时展开态 token 计数器常驻显示，便于随时查看热力图
- 会话归档后仍保留当日 agent 归类，避免饼图误显示为 Other

### 修复
- 修复 token 历史同步时的死锁导致岛无法显示
- 修复热力图今日格子缺失、返回导航错误、布局被挤压等问题

## [0.1.24] - 2026-06-24

### 改进
- 移除 Logo 右上角更新黄点，保留三点菜单上的更新提示与安装入口

## [0.1.23] - 2026-06-24

### 新增
- **Codex Desktop** 支持：会话来源识别（Desktop / CLI）、审批后焦点恢复、岛中「Open Codex / Terminal」跳转
- Desktop 工具名 `exec_command` 在审批卡片中显示为可读 Bash 命令

### 改进
- Codex hook 安装优先使用 Codex.app 自带 Node 与 Atoll.app 内置脚本路径，避免 dev 构建路径在 Desktop 中失效
- Settings 检测 hook 指向 dev 构建路径并提示重新安装

## [0.1.22] - 2026-06-24

### 改进
- **检查更新提示**：手动检查且已是最新版时，显示与浮岛风格一致的自定义卡片，替代系统原生弹窗

## [0.1.21] - 2026-06-24

### 新增
- **应用内自动更新**：启动时检测 GitHub Release 新版本，Logo 角标提示，三点菜单支持一键下载安装并重启
- CI 发版流程生成 `latest.json` 与 updater 签名产物（`.tar.gz.sig` / `.msi.sig`）

## [0.1.16] - 2026-06-23

### 新增
- **Claude Desktop** 支持：自动识别 Desktop 与 CLI 会话来源，审批后跳回正确的应用窗口
- 会话感知的焦点恢复（macOS / Windows）

### 修复
- **Windows**：修复 Windows API 导入错误导致 dev 构建失败
- **Windows**：修复系统托盘无图标问题，并放大托盘 Logo 显示
- **Windows**：修复后台 hook 健康检查与 agent hook 触发时偶发弹出终端窗口的问题
- **macOS**：启用 `objc2-foundation/NSString` feature，修复 Release 构建失败
- **macOS**：修复托盘图标 lifetime 编译错误

### 文档
- 新增 CHANGELOG，Release 说明自动从 CHANGELOG 同步

## [0.1.15] - 2026-06-22

### 新增
- **Windows**：micro island 模式放大 Logo，并显示 token 计数器

### 修复
- **Windows**：调整 micro island token 计数器指示器布局

## [0.1.14] - 2026-06-22

### 修复
- 统一 Windows 与 macOS 安装程序图标为 Atoll Logo

## [0.1.13] - 2026-06-22

### 新增
- **Windows**：micro island 模式，支持点击穿透与 session Logo 展示

### 文档
- 补充 cmd 兼容的 Windows 一行安装说明（修复在 cmd 中运行 `irm` 报错）

## [0.1.12] - 2026-06-22

### 修复
- 修复展开态 Agent 标签遮挡 Logo 与刘海区域
- **Windows**：隐藏发布版控制台窗口，优化 compact 顶栏间距

## [0.1.11] - 2026-06-22

### 修复
- **Windows**：加固 Hook bridge——端口 fallback 与单实例保护，提升连接稳定性

## [0.1.10] - 2026-06-22

### 修复
- **Windows**：Hook 命令路径使用正斜杠，兼容 Claude Code bash 执行环境
- **Windows**：剥离 Hook 脚本路径的 UNC 前缀

## [0.1.9] - 2026-06-22

### 新增
- **Windows** 平台支持：跨平台 `platform` 模块、MSI 打包与 PowerShell 一键安装

### 修复
- 补充 `icon.ico`，修复 Windows 构建 Rust 编译错误

## [0.1.8] - 2026-06-22

### 修复
- 无刘海屏上 session 列表与 token 计数器间距不足

## [0.1.7] - 2026-06-20

### 修复
- 首次安装 Hook 后 Logo 仍显示 dead 状态
- 陈旧 snapshot 加载导致在线状态误判

## [0.1.6] - 2026-06-20

### 修复
- Hook 健康检测逻辑：区分「未安装」与「已安装但 drift」
- dead Logo 与 mascot 眼睛状态显示错误

## [0.1.5] - 2026-06-20

### 新增
- Hook 漂移检测；Agent 断开时显示 dead Logo 状态
- compact / expanded 视图按 session 拆分 token 计数器

### 修复
- 修复阻塞生产构建的 TypeScript 错误

### 文档
- 用真实应用截图刷新 README 与品牌素材导出

## [0.1.4] - 2026-06-20

### 新增
- **Codex CLI** Hook 集成与专属 island mascot

### 修复
- 浮岛展开 / 收起动画与刘海屏 compact 布局
- 离线 nap 姿态显示睡帽与 zzz 动画
- `SubagentStop` Hook 不再误刷新 session 活跃状态
- 自动归档过期 session 时 UI 卡顿

## [0.1.3] - 2026-06-18

### 文档
- README 大改版：Demo GIF、视觉素材区、路线图
- 修复 README 媒体素材（PNG 格式、真实 Tauri WebView 截图）

## [0.1.2] - 2026-06-18

### 新增
- Atoll Logo 状态模型与 enter / loop / exit 动画系统
- Header Logo 指示器整合进顶栏

### 修复
- 后端 snapshot 构建、在线检测与 session 归档
- 浮岛 hover 呈现异常
- `release.sh` 完善为一键发布流程

## [0.1.1] - 2026-06-18

### 新增
- macOS 一行 `curl` 安装脚本
- 自动发布流水线与版本号同步（`sync-version.sh`）

### 修复
- 安装脚本 GitHub API 限流导致下载失败
- 全新安装时设置默认值不生效

## [0.1.0] - 2026-06-18

首个公开发布（macOS Apple Silicon）。

### 新增
- Claude Code 权限审批浮岛：多 session 聚合、会话聊天视图、Markdown 渲染
- 一键安装 Claude Hook；Always Approve 与键盘快捷键（Enter / Delete / Shift+Enter）
- Dynamic Island 风格 UI：休眠态、刘海屏适配、菜单栏 Logo 状态指示
- Agent 像素风 mascot（Clawd）、风险感知审批、请求归档与快速拒绝回复
- Session 置顶 / 归档、终端跳转、动态 token 计数器
- 设置 UI（滑块）、NSPanel 浮于菜单栏之上
- GitHub Actions 发布流水线、Homebrew cask 模板

### 修复
- 刘海 MacBook 浮岛位置、窗口控件点击、展开 / 收起过渡动画
- 非激活 panel 上 session 列表 hover、compact / expanded 布局对齐

### 变更
- 仅保留 Apple Silicon 构建（移除 Intel Mac 产物）

[0.1.29]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.29
[0.1.28]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.28
[0.1.27]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.27
[0.1.26]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.26
[0.1.25]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.25
[0.1.24]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.24
[0.1.23]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.23
[0.1.22]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.22
[0.1.21]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.21
[0.1.20]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.20
[0.1.19]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.19
[0.1.18]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.18
[0.1.17]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.17
[0.1.16]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.16
[0.1.15]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.15
[0.1.14]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.14
[0.1.13]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.13
[0.1.12]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.12
[0.1.11]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.11
[0.1.10]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.10
[0.1.9]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.9
[0.1.8]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.8
[0.1.7]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.7
[0.1.6]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.6
[0.1.5]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.5
[0.1.4]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.4
[0.1.3]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.3
[0.1.2]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.2
[0.1.1]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.1
[0.1.0]: https://github.com/sheepbooy/Atoll/releases/tag/v0.1.0
