## ADDED Requirements

### Requirement: 桌面标签页实时帧渲染
系统 SHALL 在 wxdragon GUI 的 wxNotebook 中内嵌桌面标签页，通过 screencast 帧流实时渲染 RDP 桌面画面。

#### Scenario: 打开桌面标签看到实时画面
- **WHEN** 用户在 GUI 中打开桌面标签页（关联 desktop ID）
- **THEN** 标签页内实时显示 RDP 桌面画面（10 FPS，JPEG 解码 → Bitmap::from_rgba → draw_bitmap）

### Requirement: 桌面标签页鼠标交互
系统 SHALL 支持在桌面标签页上直接进行鼠标点击操作，事件转发到 agent 执行 SendInput。

#### Scenario: 鼠标点击画面响应
- **WHEN** 用户在桌面标签页上点击某个位置
- **THEN** RDP 桌面内对应位置收到鼠标点击事件，画面实时更新

### Requirement: 桌面标签页键盘交互
系统 SHALL 支持在桌面标签页上直接进行键盘输入操作，事件转发到 agent 执行 SendInput。

#### Scenario: 键盘输入画面响应
- **WHEN** 用户在桌面标签页上按下键盘按键
- **THEN** RDP 桌面内收到对应键盘事件，画面实时更新

### Requirement: AI 自动化与人工交互共用输入链路
AI 自动化（`computer.*` CLI）和人工交互 SHALL 共用同一条 SendInput 输入注入链路。

#### Scenario: AI 点击后 GUI 标签同步显示
- **WHEN** AI 执行 `orca computer click --element-index N`
- **THEN** GUI 桌面标签页实时显示点击效果（与人工点击效果一致）
