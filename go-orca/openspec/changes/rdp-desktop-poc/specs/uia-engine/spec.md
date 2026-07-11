## ADDED Requirements

### Requirement: 获取 UIA 无障碍元素树
系统 SHALL 支持通过 `orca computer get-app-state --desktop <id> --app <app>` 获取指定应用的 UIA 无障碍元素树，包含元素索引、controlType、name、value、frame、actions。

#### Scenario: 获取计算器元素树
- **WHEN** RDP 桌面内运行 calc.exe，执行 `orca computer get-app-state --desktop d1 --app calc`
- **THEN** 返回 JSON 包含元素树（含按钮、显示框等）和截图 base64

### Requirement: 截图捕获
系统 SHALL 支持通过 GDI BitBlt 捕获桌面截图，编码为 JPEG。

#### Scenario: 截图返回
- **WHEN** 执行 `orca computer screenshot --desktop d1`
- **THEN** 返回 JPEG 格式截图（base64 编码）

### Requirement: 鼠标点击
系统 SHALL 支持通过 `orca computer click --desktop <id> --app <app> --element-index <n>` 执行语义点击（InvokePattern 或坐标点击）。

#### Scenario: 点击计算器按钮
- **WHEN** 执行 `orca computer click --desktop d1 --app calc --element-index 5`
- **THEN** 计算器对应按钮被点击，返回更新后的 app-state

### Requirement: 键盘文本输入
系统 SHALL 支持通过 `orca computer type-text --desktop <id> --app <app> --text <text>` 输入文本。

#### Scenario: 输入文本
- **WHEN** 执行 `orca computer type-text --desktop d1 --app notepad --text hello`
- **THEN** 目标应用接收到文本输入

### Requirement: 按键操作
系统 SHALL 支持通过 `orca computer press-key --desktop <id> --app <app> --key <key>` 执行按键操作。

#### Scenario: 按 Enter 键
- **WHEN** 执行 `orca computer press-key --desktop d1 --app calc --key Enter`
- **THEN** 目标应用接收到 Enter 按键

### Requirement: 列举桌面应用
系统 SHALL 支持通过 `orca computer list-apps --desktop <id>` 返回桌面内运行的应用列表。

#### Scenario: 返回应用列表
- **WHEN** 执行 `orca computer list-apps --desktop d1`
- **THEN** 返回包含进程名、PID、窗口标题的应用列表
