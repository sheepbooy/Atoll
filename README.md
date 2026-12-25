<p align="center">
  <img src="docs/assets/logo.svg" alt="Atoll" width="64" height="72" />
</p>

<h1 align="center">Atoll</h1>

<p align="center">
  <strong>macOS 顶栏 / Windows 桌面宠物的 AI 权限审批浮岛</strong><br/>
  <sub>Claude Code / Codex / Cursor / ZCode / Gemini CLI / Antigravity / OpenCode / Pi / DeepSeek Harness 的本地工作流浮岛：权限审批、任务看板、工作日报与 Token 追踪一站完成</sub>
</p>

<p align="center">
  <a href="https://github.com/sheepbooy/Atoll/releases"><img src="https://img.shields.io/github/v/release/sheepbooy/Atoll?style=flat-square&color=38BDD8&label=release" alt="Release" /></a>
  <a href="https://sheepbooy.github.io/Atoll/"><img src="https://img.shields.io/badge/官网-sheepbooy.github.io%2FAtoll-38BDD8?style=flat-square" alt="官网" /></a>
  <img src="https://img.shields.io/badge/license-MIT-9ee9b8?style=flat-square" alt="MIT" />
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows-111317?style=flat-square" alt="macOS | Windows" />
  <img src="https://img.shields.io/badge/privacy-local--first-b2ea7e?style=flat-square" alt="local-first" />
</p>

<p align="center">
  <a href="https://sheepbooy.github.io/Atoll/">官网</a> ·
  <a href="#最新功能">最新功能</a> ·
  <a href="#安装">安装</a> ·
  <a href="#接入-agent">接入 Agent</a> ·
  <a href="#视觉">视觉</a> ·
  <a href="#开发">开发</a> ·
  <a href="#路线图">路线图</a>
</p>

<br/>

<p align="center">
  <img src="docs/assets/demo.gif" alt="Atoll demo: 权限审批、置顶、归档" width="560" />
</p>

<p align="center">
  <em>权限请求 → 展开审批 → 置顶 / 归档 → 自动收回</em>
</p>

---

## 是什么

**Atoll** 是一个轻量桌面应用，在 macOS 住在屏幕顶栏菜单栏，在 Windows 以可自由拖动的透明桌面宠物常驻工作区。完整介绍、动效演示与安装说明见 **[官网](https://sheepbooy.github.io/Atoll/)**。

- **平时** — 紧凑胶囊，显示在线状态、活跃会话、待审批数量
- **有请求时** — 自动展开，展示命令详情，一键 **Approve / Deny / Always**
- **审批规则** — Settings → Approval Rules 配置持久化的自动放行/拦截规则（按 Agent、工具、命令模式 `*`/`?` 通配符、项目路径匹配）；审批卡「Always ▾」可当场把当前命令存为规则；默认开启**风险命令保护**，`rm -rf`、`sudo`、强制推送等危险命令永远不会被规则自动放行，规则命中的历史记录单独标记、可筛选
- **通知中心提醒** — Settings → Notifications 可切换提醒模式：默认**强制打断**（浮岛自动展开并置前）；**仅通知**模式不打断当前工作，发送系统通知，点击通知或浮岛即展开审批
- **全局快捷键** — Settings → Shortcuts 为「召回浮岛 / 批准 / 拒绝 / 始终允许」配置全局快捷键，听到通知声后无需切换窗口即可一键处理
- **Plan 模式** — 在顶栏回答规划问题、预览 Markdown 计划，再决定是否开始构建
- **Subagent** — 追踪子 agent 生命周期，会话内 chip 预览、列表视图与 transcript 详情，支持批量归档
- **Now Playing** — 音乐播放卡片显示当前曲目与封面，紧凑态指标器同步播放状态；支持上一首/下一首控制（macOS 经 MediaRemote 适配器 / Windows 经 SMTC 系统媒体接口）
- **滚动歌词** — 无刘海屏的紧凑胶囊中部展示当前歌词行，随播放进度自动滚动（macOS / Windows）
- **剪贴板历史** — 跨平台剪贴板历史记录，关键词搜索 + 隐私开关，敏感内容自动过滤
- **审批历史** — 审批请求持久化到本地 SQLite，重启不丢；支持关键词/会话搜索、Agent 与结果筛选，一键导出 JSON/CSV
- **Token 热力图** — 持久化每日用量，重启后继续累计；展开态计数器可查看热力图、Agent 占比与 30 天趋势
- **秒薪计数器** — 用量计数器可切换为「秒薪」模式：按月薪 ÷ 工作时长逐秒累积当日收入，价签式货币前缀（¥/$/€），收入按天持久化，热力图页切换为每日收入统计与 30 天趋势
- **蓝牙设备电量环** — 折叠浮岛为每台已连接蓝牙设备显示环形电量（鼠标/键盘/触控板/耳机图标），GATT 直读 macOS 不上报电量的第三方外设；跌破阈值发一次系统提醒，Settings → 蓝牙电量可配置开关与阈值
- **Hook 健康检测** — 自动检测并清理失效的竞争 Claude hooks，启动时补齐缺失的 lifecycle hooks
- **开机自启动** — Settings → General 可开启 Launch at login（macOS / Windows）
- **应用内更新** — 启动时自动检测新版本，三点菜单一键下载安装并重启
- **Cursor IDE** — Hook 集成、会话与 subagent 追踪、Token 统计；Shell 权限由 Cursor 自带 UI 处理，Atoll 以 observer hooks 异步监听，不阻塞 IDE；顶栏 **Open Cursor** 一键跳回 IDE
- **Gemini CLI** — Hook 集成：`BeforeTool` 阻断式审批，Shell / 写文件 / 网络抓取等有副作用的工具先经 Atoll 批准才执行，拒绝时模型直接收到阻断原因；Atoll 未运行时自动回落 Gemini 自带权限流程，不阻塞会话
- **Antigravity（macOS）** — 一键安装接入 Antigravity App 与 `agy` 本地会话，同步回合状态、最近 50 条聊天记录与 Token 用量统计，顶栏 **Open Antigravity** 一键跳转；命令权限遵循 Antigravity 原生设置，不重复弹窗
- **DeepSeek Harness** — Cordis 进程内桥接：Atoll 接管 DSH 的 `approval/request`，同步会话状态、本地聊天记录与 Token 用量统计；Atoll 不在线时自动回落 DSH 自带审批。安装写入 `~/.dsh/cordis.patch.yml` 的受管理条目，重启 DSH 后生效
- **文件中转站** — 把文件拖到浮岛上即可"投喂"Atoll：拖近时岛自动展开张嘴待喂，按存量分档播放吃掉动画、空闲形象常驻鼓肚；文件以引用方式记录（绝不移动/复制/删除原文件），面板内搜索、多选复制、在文件管理器中显示、拖出即发起原生拖拽
- **任务看板与工作日报** — 顶栏打开跨 Agent 任务看板，按待审批、运行中、异常和已完成分组查看耗时、Token、估算费用、编辑文件与测试结果；工作日报汇总本地当天项目用量与结束回合，支持手动复制
- **会话重命名、草稿与跨 Agent 交接** — 会话支持本地重命名、按会话隔离的草稿，以及可编辑最近 4 条对话后追加到目标草稿的跨 Agent 交接（由你确认发送）
- **可调节阅读面板与媒体背景控制** — 打开会话或子 Agent 聊天时浮岛自动加高，提供三档高度、底边拖拽记忆与双击复位；聊天支持搜索已加载消息、代码复制、回到最新与向前加载；媒体设置支持调节封面不透明度、磨砂程度、纯黑背景与高对比度模式
- **应用内更新说明与设置搜索** — 设置支持中英文标题与关键词检索，并可离线查看当前版本更新说明、在线查看新版本说明
- **可中断双轴弹簧物理动效** — 引入原生双轴弹簧引擎，浮岛展开/收起与面板切换支持随时中断并自然衔接，配合 Atoll 与 9 大 Agent 全新形象动效
- **中英文双语** — Settings → Display 一键切换 English / 中文，全量界面文案跟随
- **Windows 桌面宠物形态** — 透明无黑底、无顶栏遮挡的桌面宠物，默认停靠右下角，支持小/中/大尺寸、2D 自由拖拽、跨屏与边缘轻吸附，展开方向按四象限自适应；点击展开，右键原生快捷菜单，透明四角点击穿透，审批提醒与文件拖入投喂完整保留。[使用与验证说明](docs/windows-pet.md)。
- **多显示器驻留** — 多屏环境可在设置中指定浮岛固定驻留的显示器，按名称持久化，缺席时自动回落主屏
- **刘海屏适配** — 有刘海的 MacBook 上与实体刘海像素级贴合：折叠胶囊锚定刘海居中，展开态「贴顶 + 左右对称翼」随内容自适应加宽，顶栏内容不落入摄像头模组区域，展开/收起动画零平移
- **本地优先与严格离线模式** — Hook 桥接默认监听 `127.0.0.1:47777` 并以常量时间令牌校验，审批与历史数据保存在本地。仅歌词查询、远端模型定价刷新与应用内更新检测会在启用时发起可选出站请求；在设置中开启**离线模式**即可阻断全部外部 HTTP 请求。
- **审批体验与风险护栏** — 审批队列支持 `[` / `]` 快速切换、等待计时与「批准全部安全项」；支持文件变更 Diff 预览、内联编辑命令后放行、附原因拒绝以及高危命令二次确认（含敏感路径 `~/.atoll/`、`~/.ssh/`、`~/.aws/credentials`、`~/.gnupg/`、`.env*` 检测）。
- **智能规则与项目级信任** — 支持 15 分钟临时规则（TTL）、4 套快捷规则预设、无副作用规则测试器、JSON 导入导出；仓库内 `.atoll/rules.json` 的 Deny 规则始终生效，Allow 规则仅在 SHA-256 哈希经用户信任且未篡改时生效（仍受风险保护约束）。
- **命令中心与专注模式** — 会话列表展示非阻塞 Git 分支与脏文件计数；任务完成 / 失败 / 连续 3 次工具失败弹出可点击摘要提示；会话聊天支持快速追问（Claude/Codex CLI 后台续接，其余回退复制并聚焦应用）；提醒页内置 25 / 45 / 60 分钟专注模式（支持「高危仍打断」策略）。
- **审批洞察与成本治理** — 审批历史提供自动化率统计与 Top 5 放行规则一键推荐；Token 历史升级至 v3 支持按项目与模型归因分析（向后兼容 v2），并可配置每日费用预算（80% / 100% 告警）与单会话消耗速率告警（5 分钟冷却）。
- **隐私与诊断** — 剪贴板历史遵循 macOS 密码管理器敏感标记（Concealed/Transient 等）与 Windows 监控排除标记，默认过滤常见私钥/API Key 文本，数据目录权限收紧为 `0700`/`0600`；支持一键导出脱敏诊断包。

目前支持 **Claude Code**（CLI 与 Desktop）、**Codex**（CLI 与 Desktop）、**Cursor IDE**、**ZCode**（CLI 与 Desktop）、**Gemini CLI**、**Antigravity**（App 与 CLI，macOS）、**OpenCode**、**Pi** 和 **DeepSeek Harness**（Web 与 Desktop）。

## 最新功能

以下能力均已在 **v0.1.84** 正式版中提供：

- **v0.1.84 · 形象动效重塑 & Antigravity 独立形象** — 为 Antigravity 打造官方 Google 四色光晕拱形标（`#3186FF` / `#00B95C` / `#FFE432` / `#FC413D`）与零重力悬浮编排；Atoll 新增 6 种空闲微动作（`yawn` / `stretch` / `look` / `hop` / `wiggle` / `peek`）、点击果冻弹跳 Poke 互动、三层变换隔离与零残影表情切换；全线升级 9 大 Agent 角色部件动作、地面阴影联动、外围情绪装饰与悬停/按压弹簧回弹。
- **v0.1.82–v0.1.83 · 工作区、阅读体验与登录项可靠性** — 新增跨 Agent 任务看板、工作日报、会话重命名/独立草稿/跨 Agent 交接、设置搜索与离线更新说明；大面板支持三档高度与底边拖拽记忆，聊天支持搜索与代码复制，媒体支持纯黑/高对比度背景；修复 macOS 首次登记登录项与自动更新包签名校验。
- **v0.1.81 · 双轴弹簧物理、审批增强与严格离线** — 引入可中断双轴弹簧物理引擎、Diff 预览与行内编辑放行、15 分钟临时规则（TTL）、规则测试器、SHA-256 仓库信任规则、Token 项目归因与每日预算/激增告警、专注模式与严格离线模式。
- **v0.1.71–v0.1.80 · 综合提醒、自动省电与连接验证** — 顶栏铃铛或 `Cmd/Ctrl+Alt+R` 打开独立提醒面板，支持中英文自然语言创建倒计时与重复提醒（Rust 后台调度 + SQLite 本地保存，[使用与验证说明](docs/reminders.md)）；默认 10 秒无交互自动省电，鼠标/热键/拖拽/审批即时唤醒；区分配置安装与真实事件连接验证；Agent 小剧场按真实事件播放短互动。

同机固定场景对照，每组预热 30 秒、采样 60 秒；CPU 为主进程与所属 WebKit 合计，100% 表示一个核心：

| 折叠、无交互场景 | 完整动效 → 自动省电 | CPU 降幅 |
| --- | ---: | ---: |
| 无会话，媒体关闭 | 0.893% → 0.302% | 66.2% |
| 一个 Agent 工作会话 | 3.888% → 0.367% | 90.6% |
| 音乐播放、歌词启用，刘海屏折叠态 | 0.818% → 0.318% | 61.1% |

这是关闭后台维护、固定会话状态的受控对照；音乐适配器另计约 0.075% CPU，刘海屏折叠态不显示歌词。结果不能直接推算真实任务全程耗电或电池续航。[测试方法、原始数据与验收范围](docs/energy-benchmark.md)。

---

## 安装

### macOS

**推荐 — 一行命令：**

```bash
curl -fsSL https://raw.githubusercontent.com/sheepbooy/Atoll/main/scripts/install.sh | bash
```

指定版本：`ATOLL_VERSION=0.1.84 curl -fsSL .../install.sh | bash`

<details>
<summary>其他 macOS 安装方式</summary>

**Homebrew**

```bash
brew tap sheepbooy/tap
brew install --cask --no-quarantine atoll
```

**手动下载** — 从 [Releases](https://github.com/sheepbooy/Atoll/releases) 下载 `Atoll-aarch64.dmg`，拖入 Applications 后执行：

```bash
sudo xattr -cr /Applications/Atoll.app
```

> 应用尚未公证。首次启动若被拦截，在 Applications 中右键 **Open** 一次即可。

</details>

### Windows

**推荐 — 一行安装**（cmd、PowerShell、Windows 终端均可）：

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://raw.githubusercontent.com/sheepbooy/Atoll/main/scripts/install.ps1 | iex"
```

> 若在 **命令提示符 (cmd)** 中直接运行 `irm ... | iex` 会报错 `'irm' 不是内部或外部命令`——`irm` / `iex` 是 PowerShell 别名，cmd 无法识别。请使用上面的命令，或先打开 PowerShell 再安装。

已在 PowerShell 中时，可简写为：

```powershell
irm https://raw.githubusercontent.com/sheepbooy/Atoll/main/scripts/install.ps1 | iex
```

指定版本：

```cmd
set ATOLL_VERSION=0.1.84 && powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://raw.githubusercontent.com/sheepbooy/Atoll/main/scripts/install.ps1 | iex"
```

```powershell
$env:ATOLL_VERSION = "0.1.84"; irm https://raw.githubusercontent.com/sheepbooy/Atoll/main/scripts/install.ps1 | iex
```

**手动下载** — 从 [Releases](https://github.com/sheepbooy/Atoll/releases) 下载 `Atoll-x64.msi` 并安装。

> Windows 安装包（`Atoll-x64.msi`）从 **v0.1.9** 起随 Release 发布；v0.1.8 及更早版本仅含 macOS 产物。
> 首次运行若被 SmartScreen 拦截，选择「更多信息」→「仍要运行」。Hook 安装优先使用本机 Node.js，系统没有 Node 时自动回退 Atoll 自带的运行时（v0.1.67 起）。

---

## 接入 Agent

Atoll 通过应用内 **一键安装 Hook**，无需手动编辑配置文件。

<p align="center">
  <img src="docs/assets/setup.gif" alt="首次安装 Hook 全流程" width="560" />
</p>

| Agent | 安装路径 | 额外步骤 |
| --- | --- | --- |
| **Claude Code**（CLI + Desktop） | 菜单 → Settings → Agent hooks → Install | Desktop：权限选 **Ask permissions**，安装后完全退出并重启 Claude Desktop，再在 Code 标签触发一次 Bash 权限验证 |
| **Codex**（CLI + Desktop） | 同上 → Install Codex | Desktop/CLI：安装后在 Codex 中打开 `/hooks` 并信任 Atoll hook，完全退出并重启 Codex Desktop，再触发一次 shell 权限验证 |
| **Cursor**（IDE Agent） | 同上 → Install Cursor | 安装后在 Cursor Settings → Hooks 确认 hook 已加载，重启 Cursor，再在 Agent 模式触发一次 Shell 工具以验证 observer hooks；Shell 权限仍由 Cursor 自身 UI 处理 |
| **ZCode**（CLI + Desktop） | 同上 → Install ZCode | 安装后完全退出并重启 ZCode，再触发一次 shell 权限验证；Token 统计读取 `~/.zcode/cli/rollout`（含子代理归集） |
| **Gemini CLI** | 同上 → Install Gemini | 安装后在 Gemini 中打开 `/hooks` 并信任 Atoll hook，重启 Gemini，再触发一次 shell 命令验证（在 Atoll 各执行一次批准与拒绝） |
| **Antigravity**（App + CLI，macOS） | 同上 → Install Antigravity | 一键接入 Antigravity App 与 `agy` 本地会话、最近 50 条聊天记录与 Token 用量统计，顶栏一键 **Open Antigravity**；命令权限按 Antigravity 原生设置处理，不重复弹窗 |
| **OpenCode** | 同上 → Install OpenCode | OpenCode 没有 hooks 配置文件——Atoll 在其插件目录 `~/.config/opencode/plugins` 部署进程内桥接插件，安装后重启 OpenCode，再触发一次需要批准的操作验证；Atoll 不在线时 OpenCode 自带的 TUI 确认自动兜底 |
| **DeepSeek Harness**（Web + Desktop） | 同上 → Install DeepSeek Harness | DSH 没有命令 hook 管线——Atoll 在 `~/.dsh/profiles/node_modules/@atoll/dsh-bridge` 部署 Cordis 插件，并向 `~/.dsh/cordis.patch.yml` 写入受管理条目；安装后完全退出并重启 DSH，再触发一次沙箱升级或审批验证；Atoll 不在线时 DSH 自带审批自动兜底。[使用与验证说明](docs/deepseek-harness.md) |
| **Pi** | 同上 → Install Pi | Pi 没有内置权限系统——Atoll 在 `~/.pi/agent/extensions` 部署全局扩展，通过 `tool_call` 事件拦截 bash / PowerShell / write / edit 并等待 Atoll 决定；安装后重启 Pi 才会加载。Atoll 不在线时 Pi 在自己的 TUI 中询问，print/JSON 模式默认失败关闭 |

DeepSeek Harness 支持 Web / Desktop 审批、会话状态、本地聊天记录（最近 50 条用户和助手文本消息）与 Token 用量统计。

Hook 注册 `PermissionRequest`、`BeforeTool`、`PostToolUse`、`Stop` 等事件，写入 `~/.claude/settings.json`（CLI 与 Desktop 共用）、`~/.codex/hooks.json`、`~/.zcode/cli/config.json`、Cursor hooks 配置、Antigravity 配置或 `~/.gemini/settings.json`；OpenCode、Pi 与 DeepSeek Harness 例外，见上表——部署的是进程内桥接插件而非 hooks 配置；Pi 扩展和 DSH 插件运行在各自 Agent 的 Node 运行时中，不需要写入 Node 路径。使用命令 Hook 的 Agent 安装时会写入 Node.js 的绝对路径，避免 Desktop 子进程找不到 `node`；系统没有 Node 时（如全新电脑）自动回退到 Atoll 自带的运行时，无需单独安装 Node.js。

安装后可点击对应 Agent 的「验证连接」：**配置已安装 → 等待真实事件 → 连接已验证**。按上表完成信任与重启后，在该 Agent 中发送消息并触发工具调用；旧事件或其他 Agent 的事件不会完成本次验证。支持权限接入的 Agent 收到新审批时另显示「权限请求已收到」，Cursor 仅确认观察连接。60 秒无事件可重试，重新安装后验证状态重置。

> Gemini CLI 的 hook 按"项目路径 + hook 键"管理信任：安装后需在 Gemini 中执行 `/hooks` 信任 Atoll hook。Gemini 自身审批模式（如默认确认）仍会生效——Atoll 的拒绝先于 Gemini 确认生效，Atoll 的批准则在 Gemini 判定需要确认时仍走其原生确认。

卸载：Settings → Agent hooks → Uninstall（仅移除 Atoll 条目，保留你的其他 hooks）。

> 自定义端口：设置环境变量 `ATOLL_HOOK_URL`，或让 Atoll 写入 `%LOCALAPPDATA%/Atoll/bridge.json`（Hook 脚本会自动读取）。

### 快捷键

| 操作 | 按键 |
| --- | --- |
| Approve | `Enter` |
| Deny | `Delete` |
| Always approve | `Shift` + `Enter` |

另有可自定义的**系统级全局快捷键**（Settings → Shortcuts）：召回浮岛 `Cmd/Ctrl+Shift+Space`、批准 `Cmd/Ctrl+Shift+Y`、拒绝 `Cmd/Ctrl+Shift+N`，热键冲突时行内提示；召唤为切换语义，按一下展开并保持，再按收回。

---

## 视觉

### Atoll Logo 状态

菜单栏 Logo 反映 App 全局状态（与 Agent 无关）：

<p align="center">
  <img src="docs/assets/atoll-states.png" alt="Atoll Logo: 空闲 / 待审批 / 工作中 / 离线" width="560" />
</p>

| 状态 | 含义 |
| --- | --- |
| 空闲 | 在线监听，无 session、无 pending |
| 待审批 | 有权限请求等待处理 |
| 工作中 | 有活跃 Agent 会话 |
| 离线 | Hook 未就绪或 bridge 不可达 |

完整动效下，Atoll 在空闲时内置 6 种微动作（`yawn` / `stretch` / `look` / `hop` / `wiggle` / `peek`），点击小岛还能触发果冻弹跳 Poke 互动；同时会随机播放彩蛋活动（钓鱼 / 观星 / 浇花 / 听歌 / 掌机 / 咖啡 / 读书 / 灯泡 / 摸鱼 / 睡觉），全部为多段式循环与弹簧物理编排，状态切换时有 cheer / collapse / revive 一次性过场。默认开启自动省电，无交互 10 秒后暂停装饰动效，交互时恢复：

<p align="center">
  <img src="docs/assets/atoll-activities.png" alt="Atoll Logo 全部活动姿态" width="620" />
</p>

动画面板可经 `?export=brand`（实时播放，可调速）与 `?export=brand&static=1`（定格截图）查看。

### Agent 形象

9 个 Agent 均拥有独立形象与专属部件动作（悬停/按压带弹簧反馈、地面阴影与外围情绪装饰联动）：Claude 是像素风 Clawd，Codex / Cursor 使用官方品牌标，ZCode 是天蓝渐变、白色斜体 Z 的官方方块形象，Gemini 是官方四角星 spark 渐变形象（连续轮廓变形），Antigravity 是官方 Google 四色光晕拱形标（`#3186FF` / `#00B95C` / `#FFE432` / `#FC413D`，零重力悬浮编排），OpenCode 是取形官方字标的像素圆环 "o"（青色系、随心情变化），Pi 是官方珊瑚 / 蓝 / 黄三色拼块标（三部件联动），DeepSeek Harness 使用官方鲸鱼标（深蓝渐变）：

<p align="center">
  <img src="docs/assets/agent-mascots.png" alt="Claude / Codex / Cursor / ZCode / Gemini / Antigravity / OpenCode / DeepSeek Harness / Pi mascots" width="880" />
</p>

### 多 Session 与终端

<p align="center">
  <img src="docs/assets/session-overview.png" alt="多 session 菜单栏 + Claude Code 终端" width="92%" />
</p>

### 新功能预览

<p align="center">
  <img src="docs/assets/showcase.png" alt="Atoll 功能预览：菜单栏滚动歌词、Now Playing 卡片、文件投喂、文件中转站、剪贴板历史与 Hook 健康检测" width="830" />
</p>

---

## 开发

```bash
npm install          # 安装依赖
npm run tauri dev    # 启动桌面应用（需 Rust）
npm test             # 运行测试
npm run tauri build  # 打包
npm run build:app    # 打包并自动清理构建产物（.app/.dmg 保留在 release-out/）
npm run clean        # 手动清理构建产物（--all 连同 src-tauri/generated 一起删）
```

**Windows 额外要求：** Visual Studio Build Tools（C++ 工作负载）、WebView2 Runtime、Node.js（Hook 脚本）。

**macOS 额外要求：** Xcode Command Line Tools。

macOS CPU 对照使用内嵌前端的构建，避免开发服务器与热更新影响采样：

```bash
npm run build
cargo build --release --features tauri/custom-protocol --manifest-path src-tauri/Cargo.toml
python3 scripts/benchmark-energy.py --scenes idle working --output /private/tmp/atoll-energy.json
```

音乐场景先开始系统播放器播放有匹配歌词的歌曲，再使用 `--scenes media`；播放或歌词未就绪时脚本拒绝采样。详见[基准说明](docs/energy-benchmark.md)。

<details>
<summary>项目结构 & 文档素材</summary>

```
src/App.tsx                    浮岛壳层（hook 编排；面板/Header 组件与状态 hooks 拆分在 components/ 与 hooks/）
src/styles/                    样式（按域拆分，styles.css 为入口 barrel）
src-tauri/src/commands/        Tauri command（按域拆分）
src-tauri/src/session.rs       会话状态与快照组装
src-tauri/src/hook_bridge.rs   本地 HTTP 桥接（九个 Agent 的 hook 事件入口）
src-tauri/src/hooks.rs         Hook 安装 / 健康检测 / 卸载（+ hooks/ 子模块）
src-tauri/src/transcript.rs    JSONL 会话 & Token 解析
scripts/atoll-*-hook.mjs       Hook shim（随应用分发）
```

重新生成 README 截图（macOS）：

```bash
npm run capture:media    # 浮岛 UI 截图 + demo GIF
npm run export:brand     # Logo 状态 + Agent 形象
```

发布新版本（Git Bash / WSL / macOS）：

```bash
./scripts/release.sh 0.1.84
```

推送 `v*` tag 后会并行构建 macOS DMG 与 Windows MSI，并上传到 GitHub Releases。

</details>

---

## 路线图

- [ ] Apple 签名 & 公证、Intel Mac 构建
- [ ] Windows 代码签名
- [ ] 更多 Agent 适配
- [x] ZCode hook 适配
- [x] ZCode token 用量统计（rollout JSONL，含子代理归集）
- [x] Gemini CLI hook 适配（BeforeTool 阻断式审批）
- [x] Antigravity 接入（macOS App + CLI，会话/聊天记录/Token 统计与官方四色拱形标）
- [x] OpenCode 接入（插件桥接，无 hooks 管线）
- [x] DeepSeek Harness 接入（Cordis 插件桥接，审批与会话）
- [x] Pi 接入（全局扩展，`tool_call` 阻断式审批）
- [x] Cursor hook 适配
- [x] Codex hook 适配
- [x] 文件中转站（拖喂 + 原生拖出）
- [x] 刘海屏 Mac 全面适配（对称翼展开、折叠胶囊锚定刘海）
- [x] 蓝牙设备电量环、秒薪计数器、审批规则引擎
- [x] 新请求自动展开、通知中心提醒（强制打断 / 仅通知两种模式，Settings → Notifications）
- [x] 审批历史持久化、导出、会话搜索
- [x] 中英文双语 UI、多显示器驻留
- [x] 自动省电与共享媒体采样
- [x] 真实事件接入验证与权限能力区分
- [x] Agent 生命周期小剧场
- [x] 风险护栏强化、审批队列 / Diff 预览 / 编辑放行 / 附原因拒绝
- [x] 严格离线模式、剪贴板敏感过滤、脱敏诊断包导出
- [x] Git 状态胶囊、轮次摘要提示、会话快速追问与专注模式
- [x] 临时 TTL 规则、快捷预设、规则测试器、JSON 导入导出与 SHA-256 信任项目规则
- [x] 审批洞察推荐、按项目成本归因、每日预算与速率告警
- [x] 任务看板、工作日报、会话重命名 / 独立草稿 / 跨 Agent 交接
- [x] 双轴弹簧物理、可调节阅读面板高度记忆、Atoll & 全套 9 大 Agent 形象动效重构

---

## License

MIT

<p align="center">
  <sub>Built for developers who live in the terminal but refuse to context-switch for every <code>y/n</code>.</sub>
</p>
