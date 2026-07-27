# Phase 1 答题卡识别开发设计方案

## 1. 文档目标

本文是 EduFusion 第一阶段“答题卡识别 / OMR MVP”的开发设计方案，用于在进入算法实现前统一研发边界、模块职责、数据结构、识别流水线、质量控制和验收标准。

设计输入来自：

- `docs/00-overview/roadmap.md`
- `docs/00-overview/architecture-design.md`
- `docs/00-overview/module-boundaries.md`
- `docs/10-references/omrchecker-analysis.md`
- `docs/10-references/franken-ocr-integration.md`

第一阶段的核心目标是：

> 交付一个模板驱动、CPU 可运行、可测试、可复核、可通过 API/CLI 调用的答题卡客观题识别能力。

第一阶段不追求完整阅卷系统，也不把 OCR、VLM、LLM 放进主识别链路。OCR 只作为后续考生信息、主观题、文档解析的扩展边界保留。

---

## 2. 阶段范围

### 2.1 本阶段包含

1. **答题卡模板系统**
   - 页面尺寸。
   - 定位点配置。
   - 题块定义。
   - 气泡尺寸、间距、方向和选项值。
   - 字段范围表达，例如 `q1..50`。
   - 模板校验与模板展开。

2. **图像标准化**
   - 图片读取。
   - 统一处理尺寸。
   - 四角 marker 定位。
   - 四点透视矫正。
   - 可选页面外轮廓裁切作为兜底。

3. **气泡识别**
   - ROI 裁切。
   - 灰度统计。
   - 全局阈值。
   - 每题局部阈值。
   - 单选、多选、空题、模糊状态判断。
   - 置信度和质量指标计算。

4. **结构化输出**
   - 识别状态。
   - 每题答案。
   - 每个选项的证据数据。
   - 图像质量指标。
   - 标注图和复核资产引用。

5. **最小调用形态**
   - Rust library API。
   - 后续可扩展 CLI 或 HTTP API。
   - 回归测试样例。

### 2.2 本阶段不包含

1. 不实现主观题 AI 阅卷。
2. 不实现完整考试业务系统。
3. 不实现教师复核前端，只生成复核所需资产和数据。
4. 不实现复杂 OCR 主链路。
5. 不直接复刻 OMRChecker 的目录递归、CSV 追加写入和文件移动副作用。
6. 不把评分逻辑和 OMR 识别强耦合。客观题评分可作为后续服务层能力接入。

---

## 3. 设计取舍

### 3.1 候选方案

| 方案 | 描述 | 优点 | 缺点 | 结论 |
| --- | --- | --- | --- | --- |
| A. 直接移植 OMRChecker 批处理模型 | 复刻目录递归、模板、CSV 和图片输出 | 上手快，参考完整 | 与 EduFusion 服务化架构不匹配，副作用多，难以接 API | 不采用 |
| B. OMR 核心服务化重构 | 借鉴 OMRChecker 的模板、定位、阈值算法，但重构为 Rust crate API | 边界清晰，可测试，可服务化，可开源 | 需要重新设计类型和测试夹具 | 采用 |
| C. OCR/VLM 统一视觉识别 | 用 OCR 或 VLM 直接识别整张答题卡 | 对非固定版式有潜力 | 成本高、速度慢、置信度难控，不适合固定答题卡 | 后续探索 |

### 3.2 推荐方案

采用 **方案 B：OMR 核心服务化重构**。

理由：答题卡填涂识别是高度结构化问题，模板坐标、定位矫正和传统 CV 阈值算法的成本、速度和可解释性都更适合第一阶段。OCR/VLM 适合处理姓名、学校、主观题文字和试卷文档理解，应放在 Phase 2 之后逐步接入。

---

## 4. 总体架构

```text
外部调用方 / CLI / API
        |
        v
exam-runtime
  - 批次任务编排
  - 状态转换
  - 结果聚合
        |
        v
answer-sheet-engine
  - 模板加载与校验
  - fieldBlocks 展开为 bubbles
  - 题号、字段、选项映射
  - OMR 原始结果转业务结构
        |
        v
omr-engine
  - 图像读取与标准化
  - marker/page 定位
  - 透视矫正
  - ROI 采样
  - 阈值判定
  - 置信度与质量指标
        |
        v
fusion-core
  - Confidence
  - Region
  - Evidence
  - FusionError
  - 后续共享任务、文件、坐标模型
```

模块原则：

- `omr-engine` 只理解图像、气泡、阈值和识别证据，不理解考试业务。
- `answer-sheet-engine` 只理解模板、题块、题号和答题卡结构，不直接保存文件或调用数据库。
- `exam-runtime` 负责流程编排，可以在后续接入批处理、评分、人工复核和 OCR。
- `fusion-api` 和 `fusion-sdk` 只依赖标准输入输出契约，不依赖 OpenCV 细节。

---

## 5. 模块详细设计

### 5.1 `fusion-core`

第一阶段需要扩展共享基础类型。

建议类型：

```rust
pub struct ImageSize {
    pub width: u32,
    pub height: u32,
}

pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub struct Region {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub struct Confidence(pub f32);

pub enum FusionError {
    InvalidInput(String),
    TemplateInvalid(String),
    TemplateMismatch(String),
    ImageDecode(String),
    MarkerNotFound(String),
    RecognitionFailed(String),
    Unsupported(String),
}
```

设计要求：

- `Region` 使用浮点数，以兼容透视变换和缩放后的坐标。
- 对外 JSON 可以序列化为数字坐标。
- 错误类型必须能区分输入错误、模板错误、定位失败、图像解析失败和识别失败。

### 5.2 `answer-sheet-engine`

该模块负责模板语言和答题卡结构聚合。

核心职责：

1. 解析 `AnswerSheetTemplate`。
2. 校验模板字段是否完整。
3. 校验气泡 ROI 是否越界。
4. 校验字段名是否重复。
5. 展开字段范围表达。
6. 将 `field_blocks` 展开为 `BubbleSpec` 列表。
7. 将 OMR 引擎返回的气泡结果聚合为题目答案。

建议模板结构：

```json
{
  "template_id": "standard-choice-sheet-v1",
  "version": "1.0.0",
  "page": {
    "width": 1846,
    "height": 1500
  },
  "markers": {
    "strategy": "four_corner_template",
    "image": "omr_marker.png",
    "sheet_to_marker_width_ratio": 17,
    "min_matching_score": 0.3,
    "max_matching_variation": 0.41
  },
  "defaults": {
    "bubble_width": 40,
    "bubble_height": 40,
    "empty_value": ""
  },
  "field_blocks": [
    {
      "block_id": "choice_block_1",
      "field_type": "single_choice",
      "field_labels": ["q1..50"],
      "bubble_values": ["A", "B", "C", "D"],
      "origin": { "x": 121, "y": 860 },
      "bubble_gap": { "x": 59, "y": 0 },
      "label_gap": { "x": 0, "y": 50 },
      "direction": "horizontal"
    }
  ],
  "output_columns": ["q1..50"]
}
```

建议展开后的内部结构：

```rust
pub struct BubbleSpec {
    pub field_label: String,
    pub field_type: FieldType,
    pub value: String,
    pub region: Region,
}
```

字段类型第一阶段建议支持：

| 类型 | 用途 | 取值 | 是否允许多选 |
| --- | --- | --- | --- |
| `single_choice` | 单选题 | A/B/C/D/E 等 | 否 |
| `multiple_choice` | 多选题 | A/B/C/D/E 等 | 是 |
| `digit_bubbles` | 准考证号、学号 | 0-9 | 通常否 |
| `custom_bubbles` | 自定义字段 | 模板自定义 | 由模板指定 |

### 5.3 `omr-engine`

该模块负责纯 OMR 图像识别。

建议分层：

```text
OmrEngine
  -> ImageLoader
  -> PreprocessPipeline
       -> ResizeProcessor
       -> CropOnMarkersProcessor
       -> CropPageProcessor(optional fallback)
       -> PerspectiveTransformProcessor
  -> BubbleSampler
  -> ThresholdClassifier
  -> ReviewRenderer
```

核心输入：

```rust
pub struct OmrInput {
    pub image_ref: ImageRef,
    pub page: TemplatePage,
    pub markers: MarkerConfig,
    pub bubbles: Vec<BubbleSpec>,
    pub options: OmrOptions,
}
```

核心输出：

```rust
pub struct OmrOutput {
    pub status: OmrStatus,
    pub normalized_image: Option<ImageArtifact>,
    pub marked_image: Option<ImageArtifact>,
    pub bubble_results: Vec<BubbleResult>,
    pub quality: RecognitionQuality,
    pub warnings: Vec<OmrWarning>,
}
```

气泡结果：

```rust
pub struct BubbleResult {
    pub field_label: String,
    pub value: String,
    pub region: Region,
    pub mean_gray: f32,
    pub threshold: f32,
    pub marked: bool,
    pub confidence: Confidence,
    pub evidence: Evidence,
}
```

识别状态：

| 状态 | 含义 | 是否继续输出结果 |
| --- | --- | --- |
| `recognized` | 正常识别 | 是 |
| `recognized_with_warnings` | 识别完成但有多选、空题、低置信度等问题 | 是 |
| `marker_not_found` | 定位点不足或匹配分数过低 | 否 |
| `template_mismatch` | 模板与图像尺寸、定位、ROI 不匹配 | 否 |
| `image_quality_low` | 图像过暗、过亮、模糊或对比度不足 | 可选 |
| `failed` | 非预期识别失败 | 否 |

### 5.4 `exam-runtime`

该模块负责把模板、图像和 OMR 引擎组合成一次答题卡识别任务。

职责：

1. 接收 `RecognizeAnswerSheetRequest`。
2. 加载模板。
3. 展开气泡坐标。
4. 调用 `OmrEngine`。
5. 聚合题目级答案。
6. 标记是否需要人工复核。
7. 返回标准 `AnswerSheetRecognitionResult`。

第一阶段不强制实现异步任务队列，但 API 设计要兼容后续异步化。

---

## 6. 识别流水线

```mermaid
flowchart TD
    A[输入图片或扫描 PDF 页面] --> B[模板加载与校验]
    B --> C[fieldBlocks 展开为 BubbleSpec]
    C --> D[图片解码与统一缩放]
    D --> E[四角 marker 定位]
    E --> F{marker 是否可信}
    F -- 否 --> G[返回 marker_not_found]
    F -- 是 --> H[四点透视矫正]
    H --> I[缩放到模板 page 尺寸]
    I --> J[按 BubbleSpec 裁剪 ROI]
    J --> K[计算每个 ROI 平均灰度]
    K --> L[计算全局阈值]
    L --> M[计算每题局部阈值]
    M --> N[判断每个气泡是否填涂]
    N --> O[聚合为题目级答案]
    O --> P[计算置信度和质量指标]
    P --> Q[生成标注图与复核资产]
    Q --> R[输出结构化 JSON]
```

---

## 7. 核心算法设计

### 7.1 图像标准化

第一版推荐优先实现四角 marker 定位。

处理步骤：

1. 读取输入图片。
2. 缩放到配置的 `processing_width` 和 `processing_height`。
3. 对 marker 模板和输入图做灰度化、模糊和归一化。
4. 将图像分成四个象限。
5. 在多个尺度上执行模板匹配。
6. 每个象限取最佳匹配点和匹配分数。
7. 校验四个分数是否都超过 `min_matching_score`。
8. 校验四个分数差异是否小于 `max_matching_variation`。
9. 取四个 marker 中心点。
10. 执行四点透视变换。
11. 输出标准化后的答题卡图像。

页面外轮廓裁切可以作为后续兜底增强。第一版不应依赖页面边框作为主定位方案，因为学校答题卡可以通过预印 marker 得到更稳定的结果。

### 7.2 Bubble ROI 采样

每个气泡按模板展开得到 ROI。识别时对 ROI 取平均灰度：

```text
mean_gray = mean(gray_image[y : y + h, x : x + w])
```

第一版使用矩形 ROI。后续可扩展为圆形 mask、黑色像素比例、连通域面积等更稳健特征。

### 7.3 全局阈值

全局阈值用于适配不同扫描仪、纸张亮度和复印效果。

算法：

1. 收集全页所有气泡的平均灰度。
2. 排序。
3. 寻找相邻灰度值中的最大跳跃。
4. 如果最大跳跃足够明显，则取跳跃中点作为全局阈值。
5. 如果跳跃不明显，则按页面类型使用默认阈值。

建议默认参数：

```json
{
  "page_type": "white",
  "white_page_fallback_threshold": 200,
  "black_page_fallback_threshold": 100,
  "min_jump": 25
}
```

### 7.4 局部阈值

每道题单独计算局部阈值，降低局部阴影或局部印刷差异影响。

算法：

1. 对同一 `field_label` 下所有选项灰度排序。
2. 查找局部最大跳跃。
3. 如果跳跃明显，使用局部阈值。
4. 如果跳跃不明显，回退全局阈值。
5. 对选项数少于 3 的字段，使用最大值和最小值均值，或回退全局阈值。

### 7.5 填涂判断

判定规则：

```text
marked = mean_gray < threshold
```

题目级聚合：

- 没有选项命中：`blank`。
- 单个选项命中，且题型为单选：`recognized`。
- 多个选项命中，且题型允许多选：`recognized`。
- 多个选项命中，且题型不允许多选：`multiple_marked`。
- 最佳选项与次佳选项差距过小：`ambiguous`。
- 任一关键质量指标低于阈值：`needs_review`。

### 7.6 置信度模型

第一版置信度不使用机器学习模型，使用可解释规则计算。

建议输入因素：

1. 选中气泡与阈值的距离。
2. 最佳选项与次佳选项的灰度差。
3. marker 匹配分数。
4. ROI 是否越界或接近边缘。
5. 图像整体对比度。

建议输出：

```text
confidence = clamp(weighted_score, 0.0, 1.0)
```

第一版不需要追求复杂公式，但必须让每个题目和整张答题卡都有置信度，便于后续设置人工复核阈值。

---

## 8. 输出契约

### 8.1 请求结构

```json
{
  "template_id": "standard-choice-sheet-v1",
  "image": "file-id-or-path",
  "options": {
    "save_marked_image": true,
    "save_normalized_image": true,
    "include_debug": true,
    "review_confidence_threshold": 0.85
  }
}
```

### 8.2 响应结构

```json
{
  "status": "recognized_with_warnings",
  "template_id": "standard-choice-sheet-v1",
  "image": {
    "source": "file-id-or-path",
    "normalized_image": "artifact-id-or-path",
    "marked_image": "artifact-id-or-path"
  },
  "answers": [
    {
      "field_label": "q1",
      "selected": ["A"],
      "status": "recognized",
      "confidence": 0.98,
      "evidence": [
        {
          "type": "bubble_roi",
          "region": { "x": 121, "y": 860, "width": 40, "height": 40 },
          "confidence": 0.98
        }
      ]
    },
    {
      "field_label": "q2",
      "selected": [],
      "status": "blank",
      "confidence": 0.91,
      "evidence": []
    },
    {
      "field_label": "q3",
      "selected": ["B", "D"],
      "status": "multiple_marked",
      "confidence": 0.87,
      "evidence": []
    }
  ],
  "quality": {
    "marker_detected": true,
    "marker_scores": [0.72, 0.75, 0.74, 0.73],
    "global_threshold": 126.5,
    "low_confidence_fields": [],
    "blank_fields": ["q2"],
    "multiple_marked_fields": ["q3"],
    "needs_review": true
  },
  "debug": {
    "bubble_means": {
      "q1": { "A": 83, "B": 210, "C": 205, "D": 208 }
    },
    "thresholds": {
      "q1": 146.5
    }
  },
  "warnings": [
    {
      "code": "multiple_marked",
      "message": "q3 has multiple marked options but the field type is single_choice"
    }
  ]
}
```

### 8.3 人工复核标记

满足任一条件时，整张答题卡应标记 `needs_review = true`：

- marker 定位分数低但仍勉强通过。
- 任一题置信度低于请求阈值。
- 单选题出现多涂。
- 图像质量低。
- 模板版本与输入不匹配。
- ROI 越界或接近边界。

---

## 9. 错误处理

| 错误码 | 场景 | HTTP 建议 | 是否可重试 | 用户提示 |
| --- | --- | --- | --- | --- |
| `invalid_input` | 输入文件不存在、格式不支持 | 400 | 否 | 请上传 PNG/JPG 或受支持的 PDF 页面 |
| `image_decode_failed` | 图片无法解码 | 400 | 否 | 图片文件损坏或格式不受支持 |
| `template_invalid` | 模板字段缺失、重复、越界 | 400 | 否 | 请检查答题卡模板配置 |
| `marker_not_found` | 四角定位点不足或分数过低 | 422 | 可换图重试 | 未找到清晰定位点，请重新扫描或拍照 |
| `template_mismatch` | 图像和模板不匹配 | 422 | 可换模板重试 | 当前图片可能不是该模板答题卡 |
| `image_quality_low` | 过暗、过亮、模糊 | 422 | 可换图重试 | 图片质量不足，建议重新拍摄 |
| `recognition_failed` | 算法内部失败 | 500 | 可重试 | 识别失败，请稍后重试或提交复核 |
| `unsupported` | PDF、多页、OCR 等暂未支持能力 | 400 | 否 | 当前版本暂不支持该能力 |

错误返回必须保留足够诊断信息，但不要把内部 OpenCV 错误原样暴露给业务调用方。

---

## 10. OCR 接入边界

`docs/10-references/franken-ocr-integration.md` 建议使用 `franken_ocr` 作为后续 OCR 本地引擎。Phase 1 只保留接口边界，不进入 OMR 主链路。

后续 Phase 2 可新增：

```text
ocr-runtime
  -> FrankenOcrAdapter
       - library mode: OcrEngine singleton
       - cli mode: focr subprocess + JSON/NDJSON parser
  -> OcrArtifact
       - markdown
       - layout spans
       - figures
       - pages
       - warnings
       - engine provenance
```

与 Phase 1 的衔接点：

- 答题卡模板可以声明 `text_regions`，但第一阶段不识别。
- `exam-runtime` 的结果模型预留 `ocr_artifacts` 字段。
- 考生姓名、学校名称、主观题文本进入 Phase 2 或 Phase 3。
- 客观题填涂识别仍由 OMR 完成，不交给 OCR/VLM。

---

## 11. 测试策略

### 11.1 单元测试

`answer-sheet-engine`：

- `q1..4` 能正确展开为 `q1,q2,q3,q4`。
- `field_blocks` 能正确展开为 `BubbleSpec`。
- 重复字段能返回 `template_invalid`。
- 越界 ROI 能返回 `template_invalid`。
- 单选题、多选题、数字气泡题类型校验正确。

`omr-engine`：

- 全局阈值能从双峰灰度数组中找到最大跳跃。
- 全局阈值在无明显跳跃时能回退默认阈值。
- 局部阈值能处理 2 个选项和 4 个选项。
- 填涂判断符合 `mean_gray < threshold`。
- 多选、空题、模糊状态聚合正确。

### 11.2 图像级集成测试

建立 `tests/fixtures/answer-sheets/`：

```text
tests/fixtures/answer-sheets/
├── standard-v1/
│   ├── template.json
│   ├── marker.png
│   ├── sheet-clean.png
│   ├── sheet-rotated.png
│   ├── sheet-low-contrast.png
│   └── expected.json
```

最小验收样例：

1. 干净扫描图能识别全部题目。
2. 轻微旋转图能通过 marker 矫正后识别。
3. 低对比度图能产生合理阈值或进入 `needs_review`。
4. 单选多涂样例能标记 `multiple_marked`。
5. 空题样例能标记 `blank`。

### 11.3 回归测试指标

建议第一版使用以下可量化指标：

| 指标 | MVP 目标 |
| --- | --- |
| 标准模板识别通过率 | 示例集 100% |
| 单题答案准确率 | 示例集 99% 以上 |
| marker 定位失败误判率 | 失败样例不得输出成功 |
| 多涂检测 | 构造样例 100% 检出 |
| 空题检测 | 构造样例 100% 检出 |
| 输出可追溯性 | 每题包含 region、confidence、evidence |

---

## 12. 开发里程碑

### M1：模板系统可用

交付物：

- 模板 Rust 类型。
- JSON 反序列化。
- 字段范围解析。
- `field_blocks -> BubbleSpec` 展开。
- 模板校验测试。

验收：不用图像即可把模板稳定展开为所有气泡坐标。

### M2：阈值和题目聚合可用

交付物：

- ROI 灰度输入模型。
- 全局阈值算法。
- 局部阈值算法。
- 题目级状态聚合。
- 置信度初版。

验收：用纯数字灰度样例即可测试答案、多涂、空题和模糊状态。

### M3：图像标准化可用

交付物：

- OpenCV 或等价图像处理依赖接入。
- marker 模板匹配。
- 四点透视矫正。
- 标准化图片输出。

验收：旋转或透视样例能矫正到模板坐标系。

### M4：端到端识别可用

交付物：

- `ExamRuntime::recognize_answer_sheet`。
- 标准模板样例。
- 标注图生成。
- JSON 输出。
- 集成测试。

验收：至少一种标准答题卡模板可以端到端识别，并输出结构化结果和复核资产。

### M5：API/CLI Demo 可用

交付物：

- 最小 CLI 或 API 调用入口。
- 示例输入和输出。
- README 使用说明。

验收：外部开发者能按文档运行一次本地答题卡识别。

### M6：OMRChecker 启发的下一步优化

Phase 1 已经形成 Rust 服务化 OMR 主链路，后续优化应继续沿用“参考 OMRChecker 算法，避免复刻批处理副作用”的原则。当前固定 PDF、标准扫描图和已归一化图片可以进入模板 ROI 识别链路，下一步重点是把更多真实采集场景稳定归一化到模板坐标系。

交付物：

- marker/page alignment：四角 marker 检测、页面轮廓兜底和四点透视矫正。
- normalized artifact：输出矫正后的 normalized image 引用和定位诊断。
- review overlays：输出 marked overlay 或等价复核资产。
- alignment fixtures：新增标准扫描、轻微偏移/缩放、拍照/透视、marker 缺失和模板不匹配样例。
- regression metrics：记录 expected JSON 匹配率、`needs_review` 题数、定位失败率和 overlay 生成状态。

验收：

1. 标准扫描/PDF 样例 expected JSON 100% 匹配。
2. 轻微偏移或缩放样例可识别，状态不低于 `recognized_with_warnings`，并能统计 `needs_review` 题数。
3. 拍照或透视样例在 marker/page 矫正后输出 normalized overlay 和定位诊断。
4. marker 缺失、模板不匹配或页面定位不可信时，不输出成功答案。
5. 每题输出 region、confidence 和 evidence，便于人工复核和后续模板校准。

---

## 13. 依赖建议

Rust 依赖需要在实现计划阶段进一步确认。第一阶段候选：

| 能力 | 候选依赖 | 说明 |
| --- | --- | --- |
| 序列化 | `serde`, `serde_json` | 模板和输出 JSON |
| 错误处理 | `thiserror` | 平台错误类型 |
| 图像基础 | `image` | 图片读写、测试辅助 |
| OpenCV | `opencv` crate | marker 匹配、透视变换、形态学 |
| CLI | `clap` | 后续 Demo CLI |
| 测试快照 | `insta` 或 JSON golden files | 输出回归 |

依赖原则：

- 默认 CPU 可运行。
- 不强制 GPU。
- 算法核心先可测试，再接真实图像处理。
- OpenCV 接入应集中在 `omr-engine`，不要泄露到 `answer-sheet-engine` 和 API 层。

---

## 14. 风险与应对

| 风险 | 影响 | 应对 |
| --- | --- | --- |
| 模板坐标不准 | ROI 采样错误 | 先实现模板预览和越界校验 |
| marker 印刷或拍照不清晰 | 无法定位 | 返回 `marker_not_found`，不输出低可信答案 |
| 平均灰度对擦痕敏感 | 半涂、误涂难判 | 第一版输出 debug 灰度，后续加黑色像素比例和连通域特征 |
| OpenCV Rust 依赖安装复杂 | 开源使用门槛提高 | 把 OpenCV 依赖隔离在 `omr-engine`，文档说明安装方式 |
| 真实样例不足 | 指标不可信 | 从一开始建设 fixtures 和 golden expected 输出 |
| 评分与识别耦合 | 后续业务扩展困难 | Phase 1 只输出识别结果，不内置业务评分 |
| OCR 过早进入链路 | MVP 复杂度失控 | OCR 只保留边界，Phase 2 再接 `franken_ocr` |

---

## 15. 验收标准

Phase 1 完成时应满足：

1. 项目能在 `dev` 分支通过 `cargo fmt --check` 和 `cargo test --workspace`。
2. 至少一种标准答题卡模板可端到端识别。
3. 模板能通过 JSON 定义并展开为气泡 ROI。
4. 识别结果包含结构化答案、题目状态、置信度和证据区域。
5. marker 定位失败、模板不匹配、图片质量低等错误不会被伪装成成功识别。
6. 能生成标注图或等价复核资产。
7. 测试覆盖模板展开、阈值算法、题目聚合和至少一个图像级集成样例。
8. OCR 接入点清晰，但不阻塞 OMR MVP 交付。

---

## 16. 后续实施建议

下一步不直接写完整算法，而应先拆成可验证的实施计划：

1. 先实现模板类型和字段展开。
2. 再实现不依赖 OpenCV 的阈值与聚合纯逻辑。
3. 然后接入真实图像处理和 marker 矫正。
4. 最后做端到端 Demo、标注图和回归测试。

这种顺序可以避免一开始被 OpenCV、样例图片和安装环境阻塞，同时让最核心的数据结构和识别决策先稳定下来。
