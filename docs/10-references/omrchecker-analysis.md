# OMRChecker 项目分析：供 edu-fusion 答题卡识别功能参考

## 1. 文档目标

本文分析当前 `OMRChecker` 项目中可供 edu-fusion 做答题卡识别时参考的代码逻辑，重点覆盖：

1. 项目入口和批处理流程。
2. 目录结构与关键模块职责。
3. 答题卡识别流水线。
4. 页面定位、标记点定位和透视矫正。
5. 气泡坐标生成、灰度采样和阈值判定。
6. 模板、配置和评分配置格式。
7. 输出数据结构和异常分类。
8. edu-fusion 集成建议和可复用代码边界。

---

## 2. 项目定位

OMRChecker 是一个基于 Python 和 OpenCV 的 OMR 识别项目。它通过 `template.json` 描述答题卡版式，通过 OpenCV 对扫描图或手机照片进行裁切、矫正、气泡灰度采样和阈值判定，最后输出每张答题卡的答案 CSV、标注图和评分结果。

README 中给出的核心能力包括：

- 支持扫描仪图片和手机拍照图片。
- 支持不同角度、不同颜色、低分辨率、复印件等场景。
- 支持自定义答题卡布局。
- 输出 CSV 结果和带标注的检查图。

主要依赖见 `requirements.txt`：

- `numpy`
- `pandas`
- `matplotlib`
- `rich`
- `deepmerge`
- `dotmap`
- `jsonschema`
- `PyMuPDF`

代码中大量使用 `cv2`，README 要求安装 `opencv-python` 和 `opencv-contrib-python`。

---

## 3. 项目结构和关键文件

```text
OMRChecker/
├── main.py                         # 命令行入口，解析参数并调用 src.entry.entry_point
├── src/
│   ├── entry.py                    # 目录递归、配置加载、批量处理、结果写入
│   ├── template.py                 # template.json 解析，FieldBlock 和 Bubble 坐标生成
│   ├── core.py                     # ImageInstanceOps，核心识别算法
│   ├── evaluation.py               # 答案评分、答案键加载、评分解释输出
│   ├── constants/
│   │   ├── common.py               # 文件名、内置题型、错误码、颜色常量
│   │   └── image_processing.py     # 图像处理参数常量
│   ├── defaults/
│   │   ├── config.py               # config.json 默认值
│   │   └── template.py             # template.json 默认值
│   ├── processors/
│   │   ├── manager.py              # 动态加载预处理器
│   │   ├── CropPage.py             # 通过页面边框裁切和透视矫正
│   │   ├── CropOnMarkers.py        # 通过四角标记点定位和透视矫正
│   │   ├── FeatureBasedAlignment.py# 特征匹配对齐预处理器
│   │   └── builtins.py             # 内置滤镜，例如 MedianBlur、Levels
│   ├── schemas/                    # JSON schema 校验
│   └── utils/
│       ├── image.py                # 图像读取、PDF 转图、透视变换、归一化等工具
│       ├── parsing.py              # 配置合并、字段范围解析、自定义标签拼接
│       ├── file.py                 # 输出目录和 CSV 文件初始化
│       └── interaction.py          # 调试展示和统计工具
├── samples/                        # 多套示例答题卡、模板和配置
└── docs/                           # 文档和图片资源
```

---

## 4. 顶层运行流程

### 4.1 命令行入口

入口文件是 `main.py`：

- `parse_args()` 解析参数。
- `entry_point_for_args(args)` 遍历 `--inputDir` 指定的输入路径。
- 对每个根目录调用 `src.entry.entry_point(Path(root), args)`。

支持的关键参数：

| 参数 | 代码字段 | 用途 |
|---|---|---|
| `-i`, `--inputDir` | `input_paths` | 指定输入目录，默认 `inputs` |
| `-o`, `--outputDir` | `output_dir` | 指定输出目录，默认 `outputs` |
| `-a`, `--autoAlign` | `autoAlign` | README 中标注为实验性自动对齐参数 |
| `-l`, `--setLayout` | `setLayout` | 只展示模板布局，帮助调试模板 |

注意：`main.py` 解析了 `autoAlign`，但核心处理主要从 `config.json` 中读取 `alignment_params.auto_align`。如果 edu-fusion 复用时需要命令行参数覆盖配置，需要额外补齐参数合并逻辑。

### 4.2 目录递归和配置继承

核心入口是 `src/entry.py` 的：

- `entry_point(input_dir, args)`
- `process_dir(root_dir, curr_dir, args, template=None, tuning_config=CONFIG_DEFAULTS, evaluation_config=None)`

`process_dir` 的关键行为：

1. 检查当前目录是否存在 `config.json`，存在则调用 `open_config_with_defaults()` 加载并覆盖默认配置。
2. 检查当前目录是否存在 `template.json`，存在则创建新的 `Template` 实例。
3. 检查当前目录是否存在 `evaluation.json`，存在则创建 `EvaluationConfig`。
4. 扫描当前目录下的图片和 PDF：`png`、`jpg`、`jpeg`、`pdf`。
5. 排除预处理器和评分配置指定的辅助文件，例如 `omr_marker.jpg`、答案键文件。
6. 如果当前目录有图片，则初始化输出目录并调用 `process_files()`。
7. 递归处理子目录，子目录可继承父目录配置和模板。

这套递归继承机制值得 edu-fusion 参考：可以让一个批次目录放通用模板，子目录只放图片或局部配置，实现多考试、多科目、多模板的批量识别。

---

## 5. 识别流水线总览

一次图片识别的主流程在 `src/entry.py` 的 `_process_single_image()` 和 `src/core.py` 的 `ImageInstanceOps.read_omr_response()` 中完成。

```mermaid
flowchart TD
    A[main.py 解析命令行] --> B[src.entry.entry_point]
    B --> C[process_dir 递归扫描目录]
    C --> D[加载 config.json/template.json/evaluation.json]
    D --> E[ImageUtils.load_omr_image 读取图片或 PDF]
    E --> F[Template.image_instance_ops.apply_preprocessors]
    F --> G[CropPage/CropOnMarkers 等预处理]
    G --> H[read_omr_response]
    H --> I[按模板生成气泡 ROI 并计算平均灰度]
    I --> J[计算全局阈值和每题局部阈值]
    J --> K[判断每个气泡是否填涂]
    K --> L[get_concatenated_response 拼接自定义字段]
    L --> M[evaluate_concatenated_response 评分]
    M --> N[写入 Results CSV 和标注图]
```

核心调用链：

1. `process_files()` 遍历文件。
2. `ImageUtils.load_omr_image()` 返回一个或多个 `(img_name, image)`。
   - 普通图片返回一张。
   - PDF 通过 PyMuPDF 渲染为多页图片。
3. `_process_single_image()` 调用：
   - `apply_preprocessors()`
   - `read_omr_response()`
   - `get_concatenated_response()`
   - `evaluate_concatenated_response()`
4. 将结果写入 `Results_XX.csv`。

---

## 6. 模板解析和气泡坐标生成

### 6.1 Template 的职责

`src/template.py` 中的 `Template` 类负责解析 `template.json`：

- `pageDimensions`：模板页面尺寸。
- `bubbleDimensions`：气泡 ROI 矩形尺寸。
- `fieldBlocks`：题块、考号块等区域定义。
- `customLabels`：多个字段拼接成一个输出字段。
- `outputColumns`：最终 CSV 输出列顺序。
- `preProcessors`：预处理器链。
- `emptyValue`：未填涂时的默认值。

初始化流程：

1. `open_template_with_defaults(template_path)` 合并默认模板并做 schema 校验。
2. `parse_output_columns()` 解析输出列。
3. `setup_pre_processors()` 根据 `preProcessors` 动态创建预处理器实例。
4. `setup_field_blocks()` 解析每个答题区域。
5. `parse_custom_labels()` 解析自定义字段并校验字段不重叠。
6. 如果未配置 `outputColumns`，自动按字段名排序填充输出列。

### 6.2 FieldBlock 的职责

`FieldBlock` 表示一个连续气泡区域，例如一组选择题、一个考号区域、一个整数题区域。

关键字段：

| 字段 | 说明 |
|---|---|
| `origin` | 该题块左上角坐标 |
| `bubbleDimensions` | 单个气泡 ROI 宽高 |
| `bubbleValues` | 每行或每列气泡代表的取值，例如 `A/B/C/D` 或 `0..9` |
| `fieldLabels` | 每一道题或每一位字段的标签，例如 `q1..4`、`roll1..9` |
| `bubblesGap` | 同一题中相邻选项气泡间距 |
| `labelsGap` | 相邻题之间的间距 |
| `direction` | `horizontal` 或 `vertical` |
| `emptyValue` | 未填涂值 |

`FieldBlock.generate_bubble_grid()` 会把题块配置展开成二维 `Bubble` 列表：

- 外层：每个 `field_label`，例如 `q1`、`q2`。
- 内层：该题的每个选项气泡，例如 `A`、`B`、`C`、`D`。

每个 `Bubble` 保存：

- `x`
- `y`
- `field_label`
- `field_type`
- `field_value`

edu-fusion 可以复用这个思路：前端或模板管理系统只需要保存每个题块的原点、间距、气泡大小、题号范围和选项值，后端在运行时展开为每个气泡的 ROI 坐标。

### 6.3 字段范围解析

`src/utils/parsing.py` 的 `parse_fields()` 和 `parse_field_string()` 支持类似：

```json
"fieldLabels": ["q1..4"]
```

展开为：

```text
q1, q2, q3, q4
```

这对 edu-fusion 的模板编辑器很有参考价值，可以降低模板 JSON 的配置量。

---

## 7. 图像预处理和矫正逻辑

预处理器机制由 `src/processors/manager.py` 提供。`ProcessorManager` 会动态遍历 `src.processors` 包，加载继承 `Processor` 的类，然后 `Template.setup_pre_processors()` 按模板配置实例化。

### 7.1 apply_preprocessors

`src/core.py` 中 `ImageInstanceOps.apply_preprocessors()` 的逻辑：

1. 先将输入图缩放到 `config.dimensions.processing_width` 和 `processing_height`。
2. 按 `template.pre_processors` 顺序执行每个预处理器的 `apply_filter()`。
3. 任一预处理器返回 `None` 则终止，表示该图片无法识别。

这意味着预处理器链具有可插拔性。edu-fusion 可以将其抽象为：

```text
图片读取 -> 标准尺寸缩放 -> 页面裁切 -> 标记点矫正 -> 可选增强/滤波 -> 模板识别
```

### 7.2 CropPage：基于页面边框裁切

文件：`src/processors/CropPage.py`

用途：从拍照图中找到整张纸的外轮廓并做透视矫正。

核心步骤：

1. 高斯模糊并归一化。
2. 阈值截断和形态学闭运算，补齐纸张边缘。
3. Canny 边缘检测。
4. `cv2.findContours()` 找轮廓。
5. 对前 5 个最大轮廓做凸包。
6. 使用 `cv2.approxPolyDP()` 近似多边形。
7. `validate_rect()` 判断是否是四边形且接近矩形。
8. 调用 `ImageUtils.four_point_transform()` 做鸟瞰透视变换。

适用场景：

- 手机拍照存在背景区域。
- 需要先把纸张从背景中裁出来。

局限：

- 依赖纸张外轮廓清晰。
- 背景复杂、纸张边缘不完整时可能失败。

### 7.3 CropOnMarkers：基于四角标记点矫正

文件：`src/processors/CropOnMarkers.py`

用途：在答题卡四个象限中寻找同一个标记图案，例如 `omr_marker.jpg`，再用四个标记点做透视矫正。

核心步骤：

1. 加载 marker 图像。
2. 根据配置调整 marker 尺寸。
3. 对 marker 和输入图做高斯模糊、归一化，必要时做腐蚀差分增强。
4. 将图像切成四个象限。
5. 在多个缩放比例下执行 `cv2.matchTemplate()`。
6. 找到最佳缩放比例 `best_scale`。
7. 对每个象限分别匹配 marker。
8. 每个象限匹配分数必须高于 `min_matching_threshold`，并且和全局最佳分数差异不能超过 `max_matching_variation`。
9. 提取四个 marker 中心点。
10. 调用 `ImageUtils.four_point_transform()` 做透视矫正。

关键配置项：

| 配置 | 默认或示例 | 说明 |
|---|---:|---|
| `relativePath` | `omr_marker.jpg` | marker 文件相对模板目录路径 |
| `sheetToMarkerWidthRatio` | 示例中为 `17` | 根据处理宽度估算 marker 宽度 |
| `min_matching_threshold` | `0.3` | 最低模板匹配分数 |
| `max_matching_variation` | `0.41` | 四象限匹配分数允许差异 |
| `marker_rescale_range` | `(35, 100)` | marker 缩放搜索范围 |
| `marker_rescale_steps` | `10` | 缩放搜索步数 |
| `apply_erode_subtract` | `true` | 是否使用腐蚀差分增强 marker |

这个逻辑非常适合 edu-fusion 复用，因为学校答题卡通常可以预印四角定位点。相比只依赖页面边框，四角 marker 对手机拍照、纸张边缘不清晰的场景更稳。

### 7.4 ImageUtils.four_point_transform

文件：`src/utils/image.py`

`four_point_transform(image, pts)` 做标准四点透视变换：

1. `order_points()` 将四点排序为左上、右上、右下、左下。
2. 根据上下边、左右边长度计算目标宽高。
3. 构造目标矩形四点。
4. `cv2.getPerspectiveTransform(rect, dst)` 得到变换矩阵。
5. `cv2.warpPerspective()` 输出矫正后的图像。

edu-fusion 如果使用 Java、Go、Node 或 Python 实现，也应保留这一抽象：输入四个定位点，输出标准化鸟瞰图。

---

## 8. 气泡识别算法

核心实现：`src/core.py` 的 `ImageInstanceOps.read_omr_response()`。

### 8.1 标准化输入

识别开始后，代码会：

1. 将预处理后的图像缩放到 `template.page_dimensions`。
2. 如果图像最大值大于最小值，则归一化到 0 到 255。
3. 准备 `final_marked` 用于绘制识别结果。
4. 如果开启 `auto_align`，对图像做 CLAHE、gamma 调整、阈值截断、归一化和形态学操作，用于微调题块水平偏移。

### 8.2 自动对齐 auto_align

当 `config.alignment_params.auto_align` 为 `true` 时，代码会：

1. 用竖向结构元素做形态学开运算，提取竖直线或题块边界。
2. 二值化并腐蚀。
3. 对每个 `field_block` 在左右边界附近采样平均值。
4. 如果左边界或右边界显示偏移，则按 `stride` 逐步调整 `field_block.shift`。
5. 每个题块最多调整 `max_steps` 次。

关键配置在 `src/defaults/config.py`：

```json
"alignment_params": {
  "auto_align": false,
  "match_col": 5,
  "max_steps": 20,
  "stride": 1,
  "thickness": 3
}
```

这套逻辑可以帮助处理扫描件轻微水平偏移，但代码注释中也说明它偏实验性。edu-fusion 如果做生产级识别，建议把这一层作为可选增强，不要作为唯一对齐方案。

### 8.3 气泡灰度采样

代码遍历所有 `field_block.traverse_bubbles`：

1. 获取单个气泡的 ROI：

```python
x, y = (pt.x + field_block.shift, pt.y)
rect = [y, y + box_h, x, x + box_w]
```

2. 使用 `cv2.mean(img[y:y+h, x:x+w])[0]` 计算平均灰度。
3. 对每一道题的多个选项得到一个 `q_strip_vals` 数组。
4. 记录每题选项灰度标准差 `q_std_vals`。
5. 收集全页所有气泡灰度 `all_q_vals`。

这里的关键假设是：填涂气泡比未填涂气泡更黑，因此灰度值更低。

### 8.4 全局阈值 get_global_threshold

文件：`src/core.py`

`get_global_threshold(q_vals_orig, looseness=1)` 的核心逻辑：

1. 对全部气泡灰度排序。
2. 寻找排序数组中最大的灰度跳跃。
3. 将跳跃中点作为全局阈值。
4. 如果没有足够大的跳跃，则回退到页面默认阈值：
   - 白底：`GLOBAL_PAGE_THRESHOLD_WHITE = 200`
   - 黑底：`GLOBAL_PAGE_THRESHOLD_BLACK = 100`

直观理解：

```text
填涂气泡：灰度低，靠近黑色
未填涂气泡：灰度高，靠近白色
排序后两类之间应存在明显跳跃
跳跃中点就是阈值
```

这比固定阈值更适合不同亮度、不同纸张、不同扫描设备。

### 8.5 局部阈值 get_local_threshold

文件：`src/core.py`

`get_local_threshold(q_vals, global_thr, no_outliers, ...)` 针对每一道题或每个字段单独计算阈值：

1. 如果选项数量少于 3：
   - 最大灰度差小于 `MIN_GAP` 时使用全局阈值。
   - 否则使用该题最大值和最小值的均值。
2. 如果选项数量不少于 3：
   - 对本题选项灰度排序。
   - 寻找局部最大跳跃。
   - 跳跃中点作为局部阈值。
   - 如果跳跃不够明显，并且该题被判断为无离群值，则回退到全局阈值。

默认阈值参数见 `src/defaults/config.py`：

```json
"threshold_params": {
  "GAMMA_LOW": 0.7,
  "MIN_GAP": 30,
  "MIN_JUMP": 25,
  "CONFIDENT_SURPLUS": 5,
  "JUMP_DELTA": 30,
  "PAGE_TYPE_FOR_THRESHOLD": "white"
}
```

### 8.6 填涂判断

代码中的判定条件：

```python
bubble_is_marked = per_q_strip_threshold > all_q_vals[total_q_box_no]
```

即：

- 气泡 ROI 平均灰度低于阈值：视为已填涂。
- 气泡 ROI 平均灰度高于阈值：视为未填涂。

如果某题检测到多个气泡：

- `omr_response[field_label]` 会将多个选项值拼接，例如 `AB`。
- `multi_marked` 会被置为 true。

如果某题没有检测到任何气泡：

- 写入该题的 `empty_val`。

### 8.7 标注图输出

识别完成后，代码会：

1. 对已填涂气泡画深灰色矩形。
2. 在气泡旁写入识别到的选项值。
3. 对未填涂气泡画浅灰色填充矩形。
4. 将结果和原图按透明度叠加。
5. 如果 `config.outputs.save_detections` 为 true，保存到 `CheckedOMRs`。

这对 edu-fusion 很重要。生产系统应保留“识别结果可视化”能力，便于老师或管理员复核误识别。

---

## 9. 输入配置格式

### 9.1 config.json

示例：`samples/sample1/config.json`

```json
{
  "dimensions": {
    "display_height": 2480,
    "display_width": 1640,
    "processing_height": 820,
    "processing_width": 666
  },
  "outputs": {
    "show_image_level": 5
  },
  "pdf_params": {
    "pdf_page": [1, 2]
  }
}
```

默认值来自 `src/defaults/config.py`。

建议 edu-fusion 重点关注这些参数：

| 分类 | 参数 | 说明 |
|---|---|---|
| `dimensions` | `processing_width`, `processing_height` | 预处理阶段统一缩放尺寸 |
| `dimensions` | `display_width`, `display_height` | 调试展示和保存堆叠图尺寸 |
| `threshold_params` | `MIN_GAP`, `MIN_JUMP`, `CONFIDENT_SURPLUS` | 阈值判定敏感度 |
| `alignment_params` | `auto_align`, `max_steps`, `stride` | 题块微调对齐 |
| `pdf_params` | `pdf_dpi`, `pdf_page` | PDF 转图 DPI 和页码 |
| `outputs` | `save_detections` | 是否保存识别标注图 |
| `outputs` | `filter_out_multimarked_files` | 是否把多选异常文件放入人工处理目录 |

### 9.2 template.json

示例：`samples/sample1/template.json`

关键结构：

```json
{
  "pageDimensions": [1846, 1500],
  "bubbleDimensions": [40, 40],
  "customLabels": {
    "Roll": ["Medium", "roll1..9"]
  },
  "fieldBlocks": {
    "MCQ_Block_Q1": {
      "fieldType": "QTYPE_MCQ4",
      "fieldLabels": ["q1..4"],
      "bubblesGap": 59,
      "labelsGap": 50,
      "origin": [121, 860]
    }
  },
  "preProcessors": [
    {
      "name": "CropPage",
      "options": {"morphKernel": [10, 10]}
    },
    {
      "name": "CropOnMarkers",
      "options": {
        "relativePath": "omr_marker.jpg",
        "sheetToMarkerWidthRatio": 17
      }
    }
  ]
}
```

内置题型在 `src/constants/common.py` 的 `FIELD_TYPES`：

| 类型 | 取值 | 方向 |
|---|---|---|
| `QTYPE_INT` | `0` 到 `9` | vertical |
| `QTYPE_INT_FROM_1` | `1` 到 `9` 再到 `0` | vertical |
| `QTYPE_MCQ4` | `A`、`B`、`C`、`D` | horizontal |
| `QTYPE_MCQ5` | `A`、`B`、`C`、`D`、`E` | horizontal |
| `QTYPE_MCQ4_RTL` | `D`、`C`、`B`、`A` | horizontal |
| `QTYPE_MCQ5_RTL` | `E`、`D`、`C`、`B`、`A` | horizontal |

如果字段不设置 `fieldType`，也可以直接配置 `bubbleValues` 和 `direction`，实现自定义题型。

### 9.3 evaluation.json

示例：`samples/sample4/evaluation.json`

```json
{
  "source_type": "custom",
  "options": {
    "questions_in_order": ["q1..11"],
    "answers_in_order": ["B", "D", "C", "B", "D", "C", ["B", "C", "BC"], "A", "C", "D", "C"],
    "should_explain_scoring": true,
    "enable_evaluation_table_to_csv": true
  },
  "marking_schemes": {
    "DEFAULT": {
      "correct": "3",
      "incorrect": "-1",
      "unmarked": "0"
    }
  }
}
```

`src/evaluation.py` 支持：

- 标准答案：`"A"`
- 多个正确答案：`["B", "C", "BC"]`
- 带权重答案：形如 `[ ["A", 1], ["B", 0.5] ]`
- 从 CSV 读取答案键。
- 从答案卡图片读取答案键。
- 分 section 设置不同评分规则。
- 输出评分解释表。

edu-fusion 如果已有自己的考试和评分模块，可以只复用识别出的 `omr_response`，评分逻辑接入自身业务即可。

---

## 10. 输出结构

输出路径由 `src/utils/file.py` 的 `Paths` 和 `setup_outputs_for_template()` 生成。

默认输出目录结构：

```text
outputs/
└── <相对输入目录>/
    ├── CheckedOMRs/                 # 标注后的答题卡图片
    │   ├── stack/                   # 调试堆叠图
    │   └── _MULTI_/                 # 多选或特殊文件标注图
    ├── Results/
    │   └── Results_XX.csv           # 主结果 CSV
    ├── Evaluation/                  # 评分解释表
    └── Manual/
        ├── MultiMarkedFiles.csv     # 多选异常记录
        ├── ErrorFiles.csv           # 错误记录
        ├── MultiMarkedFiles/
        └── ErrorFiles/
```

主结果 CSV 列：

```text
file_id,input_path,output_path,score,<template.output_columns...>
```

每张图片会输出：

- 文件名。
- 原始输入路径。
- 标注图输出路径。
- 评分分数。
- 每个题号或字段的识别结果。

异常类型：

- `ERROR_CODES.MULTI_BUBBLE_WARN = 1`
- `ERROR_CODES.NO_MARKER_ERR = 2`

当前 `check_and_move()` 中实际移动文件的逻辑被 TODO 化，只增加统计并返回 true。edu-fusion 如果需要完整人工复核流程，需要补齐文件移动或记录状态逻辑。

---

## 11. edu-fusion 可复用设计建议

### 11.1 推荐优先复用的逻辑

| OMRChecker 逻辑 | 文件 | 推荐复用方式 |
|---|---|---|
| 模板字段展开 | `src/template.py`, `src/utils/parsing.py` | 改造成 edu-fusion 模板服务中的坐标生成器 |
| 四角 marker 定位 | `src/processors/CropOnMarkers.py` | 作为答题卡图像标准化的核心算法 |
| 页面外轮廓裁切 | `src/processors/CropPage.py` | 作为手机拍照兜底预处理 |
| 四点透视变换 | `src/utils/image.py` | 直接迁移或按语言重写 |
| 气泡 ROI 平均灰度采样 | `src/core.py` | 作为第一版 OMR 判定算法 |
| 全局和局部阈值 | `src/core.py` | 作为抗光照和抗复印件差异的关键逻辑 |
| 标注图输出 | `src/core.py` | 用于识别结果复核和问题定位 |
| PDF 转图 | `src/utils/image.py` | 如 edu-fusion 支持扫描 PDF 上传，可复用思路 |

### 11.2 建议不要直接照搬的部分

1. **入口和目录递归强绑定文件系统**
   - OMRChecker 偏命令行批处理。
   - edu-fusion 可能是 Web/API 系统，应将处理逻辑改造成服务函数或异步任务。

2. **全局状态和输出副作用**
   - `STATS`、CSV 追加写入和图片保存与业务逻辑耦合较深。
   - 建议 edu-fusion 返回结构化识别结果，由业务层决定入库、导出或保存图片。

3. **异常文件移动逻辑未完成**
   - `check_and_move()` 当前只是 TODO。
   - edu-fusion 应实现明确的识别状态：成功、多选、定位失败、模板不匹配、图片质量不足。

4. **评分逻辑和识别逻辑耦合在批处理流程中**
   - 建议 edu-fusion 拆分为：识别服务、评分服务、复核服务。

5. **auto_align 仍偏实验性**
   - 可保留作为补充，但不要替代基于定位点的标准化流程。

### 11.3 建议在 edu-fusion 中抽象的服务接口

建议把 OMRChecker 的逻辑拆成以下模块：

```text
TemplateService
  - 保存模板元数据
  - 展开 fieldBlocks 为 Bubble ROI 列表
  - 校验模板是否越界、字段是否重复

ImageNormalizeService
  - 读取图片/PDF
  - 页面裁切
  - marker 定位
  - 透视矫正
  - 标准尺寸缩放

BubbleRecognitionService
  - 对每个 Bubble ROI 采样
  - 计算全局阈值
  - 计算每题局部阈值
  - 输出每题选项、置信度和多选状态

ReviewAssetService
  - 生成标注图
  - 保存中间调试图
  - 关联原图和识别结果

ScoringService
  - 根据 edu-fusion 题库和标准答案评分
  - 支持多选、部分分、客观题/主观题混合
```

推荐核心识别接口：

```json
{
  "templateId": "template_001",
  "image": "uploaded-file-id-or-path",
  "options": {
    "saveDebugImages": true,
    "detectMultiMarked": true
  }
}
```

推荐返回结构：

```json
{
  "status": "success",
  "normalizedImageId": "...",
  "markedImageId": "...",
  "answers": {
    "q1": "A",
    "q2": "C",
    "q3": "",
    "q4": "BD"
  },
  "quality": {
    "markerDetected": true,
    "globalThreshold": 126.5,
    "multiMarkedQuestions": ["q4"],
    "emptyQuestions": ["q3"]
  },
  "debug": {
    "bubbleMeans": {
      "q1": {"A": 83, "B": 210, "C": 205, "D": 208}
    }
  }
}
```

当前 OMRChecker 只返回答案字符串，edu-fusion 建议额外返回每个选项的灰度值、阈值、是否命中和置信度，方便前端复核和自动纠错。

---

## 12. 推荐的 edu-fusion 第一版实现路线

### 阶段 1：模板和坐标系统

1. 设计答题卡模板数据表：页面宽高、题块、气泡大小、间距、题号范围、选项值。
2. 复用 `parse_fields()` 的范围表达能力，例如 `q1..50`。
3. 实现后端模板展开：`fieldBlocks -> bubbles[]`。
4. 做模板预览图，类似 `draw_template_layout()`。

### 阶段 2：图像标准化

1. 优先要求答题卡四角印 marker。
2. 实现 `CropOnMarkers` 逻辑：四象限模板匹配、四点透视矫正。
3. 对 marker 识别失败的图片返回明确状态，不直接进入气泡识别。
4. 可选加入 `CropPage` 作为手机拍照兜底。

### 阶段 3：气泡识别

1. 按模板坐标裁剪每个气泡 ROI。
2. 计算每个 ROI 平均灰度。
3. 使用全局阈值加局部阈值判定填涂。
4. 输出答案、多选、空题和调试灰度信息。

### 阶段 4：复核和评分

1. 生成标注图并保存。
2. 前端提供人工复核页面，展示原图、标注图、识别结果和每题灰度。
3. 将识别结果接入 edu-fusion 自有试卷、题库、标准答案和评分规则。

### 当前项目落地状态和下一步优化重点

截至当前实现，edu-fusion 已经完成了 OMRChecker 思路中的“模板驱动 + ROI 采样 + 自适应阈值 + 结构化聚合”主链路。固定模板 PDF、标准扫描图或已经归一化到模板坐标系的图片，可以通过 `exam-runtime` 的文件/PDF 入口进入识别流程，并用真实样例 fixture 对 expected JSON 做回归验证。

当前仍需要从 OMRChecker 继续吸收的能力主要集中在图像标准化层，而不是批处理输出层：

1. **marker/page 对齐和透视矫正**
   - 优先把四角 marker 检测、页面外轮廓裁切和四点透视变换接入 `omr-engine`。
   - 对手机拍照、轻微旋转、扫描缩放和裁边样例，先产出 normalized image 和定位诊断，再进入 ROI 采样。
   - marker 不足、匹配分数过低或页面轮廓不可信时，应返回 `marker_not_found` 或 `template_mismatch`，不要伪装成成功识别。

2. **复核资产和诊断输出**
   - 在结果中保留每个气泡的 region、mean gray、threshold、marked、confidence。
   - 生成 normalized overlay 和 marked overlay，便于人工复核和模板校准。
   - 对低置信度、单选多涂、空题、ROI 边界异常给出可追踪 warning。

3. **模板校准工具链**
   - 继续使用 Rust 模板结构，不直接复用 OMRChecker 的 `template.json` 运行时。
   - 借鉴 OMRChecker 的模板预览和布局调试能力，为 edu-fusion 模板管理提供 overlay、候选气泡检测和 golden fixture。

4. **批量和评分作为服务层能力**
   - 不复刻 OMRChecker 的目录递归、CSV 追加和文件移动副作用。
   - 后续批量识别应由 `exam-runtime` 或业务服务编排，评分应基于 edu-fusion 自有试卷、题目和标准答案模型。

建议下一阶段的可量化反馈指标：

| 指标 | 目标 |
| --- | --- |
| 标准扫描/PDF 样例 | expected JSON 100% 匹配 |
| 轻微偏移/缩放样例 | 状态不低于 `recognized_with_warnings`，并统计 `needs_review` 题数 |
| 拍照/透视样例 | 接入 marker/page 矫正后能输出 normalized overlay 和定位诊断 |
| 失败样例 | marker 缺失、模板不匹配不得输出成功答案 |
| 复核资产 | 每题有 region、confidence、evidence，整页有 normalized/marked overlay |

---

## 13. 关键代码阅读索引

按 edu-fusion 开发时的阅读顺序建议：

1. `main.py`
   - 理解命令行入口和参数。
2. `src/entry.py`
   - 理解批处理流程、配置继承、输出写入。
3. `src/template.py`
   - 理解模板如何变成气泡坐标。
4. `samples/sample1/template.json`
   - 理解实际模板配置样例。
5. `src/core.py`
   - 理解气泡识别和阈值判定。
6. `src/processors/CropOnMarkers.py`
   - 理解四角 marker 定位。
7. `src/processors/CropPage.py`
   - 理解纸张边界裁切。
8. `src/utils/image.py`
   - 理解图像读取、PDF 转图和透视变换。
9. `src/evaluation.py`
   - 如果需要参考评分规则，再阅读该文件。
10. `src/defaults/config.py` 和 `src/constants/common.py`
    - 理解默认参数和内置题型。

---

## 14. 风险点和改进建议

1. **固定 ROI 坐标依赖模板精度**
   - 如果打印缩放、拍照变形或纸张裁切不稳定，识别会受影响。
   - 建议 edu-fusion 强制使用四角定位点，并在识别前做标准化。

2. **平均灰度对划线、半涂、橡皮擦痕迹敏感**
   - 第一版可复用平均灰度。
   - 后续可增加黑色像素比例、连通域面积、圆形区域掩膜等特征。

3. **多选处理只拼接字符串**
   - edu-fusion 应区分“允许多选题”和“单选题异常多涂”。

4. **缺少置信度模型**
   - 建议根据“命中气泡灰度与阈值差值”“最佳选项和次佳选项差值”计算置信度。

5. **配置和业务概念需要解耦**
   - OMRChecker 的 `q1`、`Roll` 是字符串字段。
   - edu-fusion 应映射到试卷题目 ID、学生 ID、考试 ID 等业务实体。

6. **批处理输出 CSV 不适合作为服务内部接口**
   - edu-fusion 应用 JSON 或数据库记录作为内部数据结构，CSV 只作为导出格式。

---

## 15. 总结

OMRChecker 最值得 edu-fusion 参考的是三层逻辑：

1. **模板驱动识别**：用 JSON 描述页面、题块、气泡大小、间距、题号和选项，运行时展开为 ROI。
2. **定位和标准化**：用页面边框或四角 marker 找到答题卡区域，再做四点透视矫正。
3. **自适应阈值填涂判定**：对所有气泡和单题气泡分别计算灰度阈值，用局部阈值判断每个气泡是否填涂。

edu-fusion 不建议直接复制命令行批处理和 CSV 输出层，而应把上述逻辑重构为可调用的识别服务，返回结构化答案、质量指标、调试数据和复核图片。这样既能复用 OMRChecker 的成熟识别思路，又能更好接入 edu-fusion 的考试、题库、学生和评分业务模型。
