# EduFusion 架构与设计方案

## 1. 设计目标

EduFusion 是面向教育行业的多模态 AI 基础设施平台。当前阶段以考试智能识别为第一落点，建设基于 Rust AI Runtime 的 OMR、OCR、文档理解和 AI 阅卷基础能力。

设计目标包括：

- 提供高性能答题卡识别能力。
- 提供可扩展 OCR 能力。
- 支持后续试卷文档理解和 AI 阅卷。
- 形成可复用的教育垂直领域 AI 基础服务。
- 通过统一 API 对接 Java、Web、批处理和学校业务系统。
- 保持模型后端可替换，避免业务层绑定具体模型或推理框架。

核心设计思想：

> 不用一个大模型解决所有问题，而是按任务类型选择最合适的 AI 或计算机视觉能力。

任务分层：

| 任务类型 | 推荐能力 | 原因 |
| --- | --- | --- |
| 结构化填涂识别 | OMR + CV | 坐标固定、规则明确、性能高、成本低 |
| 印刷体或手写文字识别 | OCR | 适合文字抽取，可通过后端插件演进 |
| 试卷、公式、图片等复杂文档理解 | VLM / Document AI | 需要视觉和语言联合理解 |
| 主观题评分、知识点反馈 | LLM / VLM / RAG | 需要推理、生成和证据整合 |
| 课堂语音视频分析 | ASR / TTS / Video AI | 属于长期多模态扩展 |

## 2. 总体架构

EduFusion 采用分层架构：

```text
Education Applications
        |
        v
EduFusion API Layer
        |
        v
Education Capability Layer
        |
        +-- Exam Runtime
        |     +-- OMR Engine
        |     +-- Answer Sheet Engine
        |     +-- Subjective Answer Pipeline
        |
        +-- OCR Runtime
        |     +-- OCR Backend Adapter
        |
        +-- Document AI Runtime
        |     +-- VLM Backend Adapter
        |
        +-- Language Runtime
        |     +-- LLM Backend Adapter
        |     +-- RAG Adapter
        |
        +-- Speech Runtime
        |     +-- ASR Backend Adapter
        |     +-- TTS Backend Adapter
        |
        v
Rust AI Runtime
        |
        +-- Model Loading
        +-- Inference Execution
        +-- Resource Management
        +-- Performance Optimization
        |
        v
Inference Backends
        |
        +-- Candle
        +-- ONNX Runtime
        +-- TensorRT
        +-- Whisper.cpp
        +-- OpenCV
        +-- External Model Services
```

职责边界：

- **Education Applications**：考试系统、教务系统、教师端、学生端、管理后台等业务应用。
- **EduFusion API Layer**：对外提供 HTTP/gRPC/SDK 接口，隐藏底层模型和算法复杂度。
- **Education Capability Layer**：封装教育场景能力，例如答题卡识别、试卷解析、AI 阅卷。
- **Rust AI Runtime**：负责模型加载、推理执行、资源管理和性能优化。
- **Inference Backends**：具体推理框架、视觉算法库和模型服务。

## 3. 推荐工程结构

推荐仓库名：`edu-fusion`。

Rust Workspace 初始结构建议：

```text
edu-fusion
├── Cargo.toml
├── README.md
├── LICENSE
├── docs
│   ├── roadmap.md
│   └── architecture-design.md
├── crates
│   ├── fusion-core
│   ├── fusion-runtime
│   ├── fusion-api
│   ├── fusion-model
│   ├── fusion-sdk
│   ├── exam-runtime
│   ├── omr-engine
│   ├── answer-sheet-engine
│   ├── ocr-runtime
│   ├── document-ai-runtime
│   ├── language-runtime
│   └── speech-runtime
├── services
│   ├── vision-service
│   ├── llm-service
│   └── speech-service
├── examples
│   ├── omr-demo
│   ├── ocr-demo
│   └── document-ai-demo
└── tests
    ├── fixtures
    └── regression
```

模块职责：

| 模块 | 职责 |
| --- | --- |
| `fusion-core` | 公共类型、错误模型、任务模型、坐标模型、置信度模型 |
| `fusion-runtime` | 推理运行时抽象、资源管理、后端注册、任务调度 |
| `fusion-model` | 模型元数据、模型配置、模型仓库与版本管理 |
| `fusion-api` | HTTP/gRPC API、错误码、请求响应结构 |
| `fusion-sdk` | 面向外部系统的 SDK 封装 |
| `exam-runtime` | 考试场景编排，聚合 OMR、OCR、文档理解和评分能力 |
| `omr-engine` | 图像预处理、校正、模板匹配、填涂识别 |
| `answer-sheet-engine` | 答题卡模板、题号映射、考生信息区域、结果聚合 |
| `ocr-runtime` | OCR 统一接口和后端适配 |
| `document-ai-runtime` | PDF/试卷文档理解、VLM 后端适配 |
| `language-runtime` | LLM、RAG、评分辅助、文本智能能力 |
| `speech-runtime` | ASR、TTS、语音评测等扩展能力 |
| `vision-service` | 图像类能力服务化部署 |
| `llm-service` | 语言模型能力服务化部署 |
| `speech-service` | 语音能力服务化部署 |

## 4. 核心抽象

### 4.1 统一任务模型

EduFusion 的对外能力应抽象为任务。任务具备输入、输出、状态、错误和审计信息。

建议基础字段：

```json
{
  "task_id": "string",
  "task_type": "omr_recognition | ocr_recognition | document_parse | ai_grading",
  "input": {},
  "output": {},
  "status": "pending | running | succeeded | failed | needs_review",
  "confidence": 0.0,
  "errors": [],
  "evidence": [],
  "created_at": "datetime",
  "completed_at": "datetime"
}
```

设计要求：

- 任务输出必须可追踪。
- AI 结果必须携带置信度。
- 高风险结果应支持 `needs_review` 状态。
- 错误信息要区分输入错误、模板错误、模型错误、运行时错误和业务规则错误。

### 4.2 坐标与证据模型

考试识别强依赖图像坐标和原始证据。所有识别结果应尽量保留来源区域。

建议字段：

```json
{
  "page": 1,
  "region": {
    "x": 120,
    "y": 240,
    "width": 80,
    "height": 32
  },
  "source_image": "path-or-object-id",
  "confidence": 0.98,
  "evidence_type": "roi | text | image_crop | model_reason"
}
```

设计要求：

- OMR、OCR、VLM 输出都应包含坐标或页码溯源。
- 原图裁剪可作为人工复核证据。
- AI 阅卷不能只输出分数，应输出理由和引用证据。

### 4.3 后端插件模型

OCR、VLM、LLM、ASR 等能力应使用后端插件模型。上层业务依赖统一接口，不依赖具体模型。

示例接口：

```rust
pub trait Backend<I, O> {
    fn name(&self) -> &str;
    fn version(&self) -> &str;
    fn infer(&self, input: I) -> Result<O, FusionError>;
}
```

OCR 后端可进一步定义为：

```rust
pub trait OCRBackend {
    fn recognize(&self, image: ImageInput) -> Result<OCRResult, FusionError>;
}
```

VLM 后端可定义为：

```rust
pub trait VLMBackend {
    fn parse_document(&self, input: DocumentInput) -> Result<DocumentParseResult, FusionError>;
}
```

设计要求：

- 后端注册、配置和调用应由 Runtime 管理。
- 同一能力可以有多个后端实现。
- 后端输出需要转换为 EduFusion 标准结果模型。
- 后端错误不能直接泄露到业务层，应统一映射为平台错误。

## 5. OMR 答题卡识别设计

### 5.1 适用场景

OMR 适合处理高度结构化的填涂类数据，包括：

- 选择题。
- 准考证号。
- 学号。
- 班级编号。
- 条形码或数字区域。

这些场景具有坐标固定、格式固定、规则明确的特点，因此优先采用传统计算机视觉，而不是大模型。

### 5.2 处理流程

```text
答题卡图片
   |
   v
图像预处理
   |
   v
旋转校正
   |
   v
透视变换
   |
   v
模板匹配
   |
   v
ROI 区域切割
   |
   v
黑色像素统计 / 填涂判断
   |
   v
结果聚合与置信度计算
   |
   v
结构化答案结果
```

### 5.3 模板系统

答题卡识别必须由模板驱动。模板负责定义页面结构、定位点、题组、选项区域和考生信息区域。

建议模板字段：

```json
{
  "template_id": "standard-answer-sheet-v1",
  "page_size": {
    "width": 2480,
    "height": 3508
  },
  "anchors": [],
  "sections": [
    {
      "section_id": "choices",
      "type": "single_choice",
      "questions": [],
      "regions": []
    },
    {
      "section_id": "student_id",
      "type": "digit_bubbles",
      "regions": []
    }
  ],
  "thresholds": {
    "filled_ratio": 0.6,
    "ambiguous_ratio": 0.4
  }
}
```

设计要求：

- 模板应与算法解耦。
- 模板应支持版本管理。
- 模板阈值可配置。
- 模板匹配失败应明确返回错误，而不是输出低可信结果。
- 多选、漏选、重涂、涂抹不清等情况要有明确状态。

### 5.4 OMR 输出模型

建议输出：

```json
{
  "template_id": "standard-answer-sheet-v1",
  "student": {
    "exam_number": "1234567890",
    "student_id": "20260001"
  },
  "answers": [
    {
      "question_no": 1,
      "selected": ["A"],
      "status": "recognized",
      "confidence": 0.99,
      "evidence": []
    }
  ],
  "warnings": []
}
```

状态建议：

| 状态 | 含义 |
| --- | --- |
| `recognized` | 正常识别 |
| `blank` | 未填涂 |
| `multiple` | 多选或疑似多选 |
| `ambiguous` | 填涂不清或阈值边界 |
| `template_mismatch` | 模板匹配失败 |
| `needs_review` | 需要人工复核 |

## 6. OCR Runtime 设计

### 6.1 目标

OCR Runtime 用于识别非结构化文字，包括：

- 考生姓名。
- 学校名称。
- 主观题文字。
- 手写答案区域。

### 6.2 架构

```text
ocr-runtime
    |
    +-- OCRBackend trait
    |
    +-- PaddleOCR Adapter
    |
    +-- franken_ocr Adapter
    |
    +-- Other OCR Adapters
```

### 6.3 输出模型

OCR 输出应包含文本、坐标、置信度和原始后端信息。

```json
{
  "text_blocks": [
    {
      "text": "张三",
      "region": {
        "x": 100,
        "y": 120,
        "width": 60,
        "height": 24
      },
      "confidence": 0.93,
      "backend": "paddleocr"
    }
  ]
}
```

设计要求：

- OCR 结果和 OMR 结果要能合并为考试识别结果。
- 低置信度文本需要进入人工复核或保留原图。
- OCR 后端可以本地部署，也可以对接外部模型服务。

## 7. Document AI 与 VLM 设计

### 7.1 目标

Document AI Runtime 用于处理 PDF 试卷、图片试卷和复杂文档理解任务。

场景包括：

- 导入 PDF 试卷。
- 自动解析题目。
- 提取公式。
- 理解图片。
- 生成结构化试题。

### 7.2 处理流程

```text
试卷 PDF / 图片
   |
   v
页面渲染与预处理
   |
   v
版面分析
   |
   v
VLM / OCR-VL 文档理解
   |
   v
题目切分与结构化
   |
   v
结构化试题输出
```

### 7.3 结构化试题模型

```json
{
  "questions": [
    {
      "question_id": "q1",
      "question_no": "1",
      "type": "single_choice",
      "content": "题干内容",
      "options": [],
      "images": [],
      "formulas": [],
      "knowledge": [],
      "source": {
        "page": 1,
        "region": {}
      },
      "confidence": 0.86
    }
  ]
}
```

设计要求：

- 输出必须保留页码和区域溯源。
- 低置信度题目结构应标记为需要人工复核。
- 模型候选包括 PaddleOCR-VL、Qwen-VL、InternVL 和其他垂直领域视觉模型。
- VLM 能力应作为可替换后端，不应写死到业务流程。

## 8. AI 阅卷扩展设计

AI 阅卷属于高风险业务能力，应放在基础识别能力稳定之后推进。

### 8.1 输入依赖

AI 阅卷依赖：

- OMR 客观题识别结果。
- OCR 主观题文本或原图裁剪。
- VLM 试题结构化结果。
- 评分标准。
- 学科知识库或 RAG 资料。

### 8.2 输出要求

AI 阅卷输出不能只有分数，必须包含：

- 分数。
- 评分理由。
- 证据引用。
- 置信度。
- 是否需要人工复核。
- 模型版本和评分规则版本。

示例：

```json
{
  "question_id": "q5",
  "score": 8,
  "max_score": 10,
  "reason": "答案覆盖主要得分点，但缺少关键步骤。",
  "evidence": [],
  "confidence": 0.78,
  "status": "needs_review",
  "model_version": "llm-backend-v1",
  "rubric_version": "rubric-v1"
}
```

### 8.3 风控原则

- 高风险评分必须进入人工复核。
- AI 评分结果必须可追踪。
- 评分规则、模型版本和输入证据需要保存。
- 企业版应提供审计、权限、复核流程和学校业务系统集成。

## 9. API 设计方向

### 9.1 API 形态

推荐同时支持：

- HTTP API：便于 Web、Java、Python 和外部系统集成。
- gRPC API：适合高吞吐、内部服务调用和强类型接口。
- SDK：封装常见业务调用。
- CLI：用于调试、Demo 和批处理。

### 9.2 核心接口草案

| 接口 | 用途 |
| --- | --- |
| `POST /v1/exam/answer-sheet/recognize` | 答题卡识别 |
| `POST /v1/ocr/recognize` | OCR 文字识别 |
| `POST /v1/document/parse` | 试卷文档解析 |
| `POST /v1/grading/assist` | AI 辅助阅卷 |
| `GET /v1/tasks/{task_id}` | 查询异步任务状态 |
| `GET /v1/models` | 查询可用模型和后端 |
| `GET /v1/templates` | 查询答题卡模板 |

### 9.3 同步与异步

- 小图片、单页答题卡可支持同步接口。
- 批量答题卡、PDF、VLM、AI 阅卷应支持异步任务。
- 异步任务必须有状态查询、错误信息和结果下载机制。

## 10. 部署设计

### 10.1 部署形态

| 形态 | 场景 | 特点 |
| --- | --- | --- |
| 单机 CPU | OMR、基础 OCR、Demo | 部署简单，成本低 |
| 单机 GPU | VLM、LLM、复杂 OCR | 适合原型和小规模推理 |
| 服务集群 | 批量考试识别 | API 网关 + Worker + 队列 |
| 私有化部署 | 学校或区域教育局 | 数据本地化、权限、审计 |
| 云服务 | 标准 API 商业化 | 弹性、计费、运营看板 |

### 10.2 推荐服务架构

```text
Client / Java Business System
        |
        v
EduFusion API Gateway
        |
        +-- Sync Recognition Path
        |
        +-- Async Task Queue
                  |
                  v
              Worker Pool
                  |
                  +-- OMR CPU Worker
                  +-- OCR Worker
                  +-- VLM GPU Worker
                  +-- LLM Worker
```

设计要求：

- OMR Worker 优先支持 CPU 高吞吐。
- OCR/VLM/LLM Worker 可按资源类型拆分。
- 批处理场景通过队列削峰。
- 结果和证据文件应接入对象存储或本地文件存储。

## 11. 数据流设计

### 11.1 答题卡识别数据流

```text
上传图片
  -> 选择或自动匹配模板
  -> 图像预处理
  -> OMR 识别
  -> OCR 补充识别
  -> 结果聚合
  -> 置信度判断
  -> 输出 JSON / 人工复核
```

### 11.2 试卷解析数据流

```text
上传 PDF
  -> 页面渲染
  -> Layout 分析
  -> OCR/VLM 文档理解
  -> 题目切分
  -> 结构化试题
  -> 人工校验
```

### 11.3 AI 阅卷数据流

```text
结构化试题 + 学生答案 + 评分标准
  -> 客观题规则判分
  -> 主观题 AI 辅助评分
  -> 证据与理由生成
  -> 置信度判断
  -> 人工复核
  -> 最终成绩
```

## 12. 错误处理与质量控制

错误类型建议：

| 错误类型 | 示例 | 处理方式 |
| --- | --- | --- |
| 输入错误 | 文件损坏、格式不支持 | 返回明确错误码 |
| 模板错误 | 模板不存在、模板不匹配 | 终止识别并提示模板问题 |
| 图像质量错误 | 模糊、倾斜过大、阴影严重 | 标记需要复核或重新上传 |
| 后端错误 | OCR/VLM/LLM 调用失败 | 记录后端、重试策略和降级结果 |
| 低置信度 | 填涂边界、文字不清 | 输出 `needs_review` |
| 业务规则错误 | 多选题规则冲突 | 返回可解释业务错误 |

质量控制机制：

- 标准样例集。
- 回归测试集。
- 置信度阈值。
- 人工复核队列。
- 结果审计日志。
- 模型版本和模板版本管理。

## 13. 测试策略

### 13.1 单元测试

覆盖：

- 模板解析。
- 坐标转换。
- ROI 切割。
- 填涂阈值判断。
- OCR 结果归一化。
- 错误映射。

### 13.2 集成测试

覆盖：

- 图片到 OMR 结果的完整流程。
- OMR + OCR 聚合流程。
- PDF 到结构化试题流程。
- API 请求响应。

### 13.3 回归测试

建立固定测试集：

- 标准答题卡。
- 轻微倾斜答题卡。
- 模糊答题卡。
- 多选、漏选、涂抹不清样例。
- 不同扫描分辨率样例。

每次算法或模板变更后输出差异报告。

### 13.4 性能测试

关注：

- 单张答题卡识别耗时。
- 批量吞吐量。
- CPU 占用。
- 内存占用。
- OCR/VLM/LLM 后端延迟。

## 14. 开源与企业边界设计

### 14.1 Community Edition

建议开源：

- Runtime 抽象。
- OMR/OCR 基础能力。
- 模型适配接口。
- API 和 SDK 基础实现。
- Demo、样例模板和测试工具。
- 文档和贡献规范。

### 14.2 Enterprise Edition

建议私有化：

- 智能阅卷产品化流程。
- AI 批改。
- 教师助手。
- 学情分析。
- 知识图谱。
- 多租户。
- 权限、审计、运营后台。
- 学校业务系统深度集成。

边界原则：

- 基础设施能力开源，场景闭环能力商业化。
- 接口和数据结构尽量开放，企业功能通过插件或扩展服务接入。
- 避免开源版成为无法运行的空壳，Community Edition 必须有完整 Demo 和可验证能力。

## 15. 安全、隐私与合规

教育数据通常包含学生个人信息和考试数据，设计时应预留安全与合规能力。

建议：

- 上传文件支持本地化存储和私有化部署。
- 学生姓名、准考证号、学号等字段应支持脱敏。
- 任务日志避免记录完整敏感内容。
- AI 阅卷结果需要可审计。
- 企业版提供权限、租户隔离、数据保留策略和操作日志。
- 模型服务调用外部 API 时必须显式配置，默认不外发敏感数据。

## 16. 后续设计文档建议

当前文档是总体设计。后续建议继续拆分以下专题文档：

1. `docs/00-overview/module-boundaries.md`：Rust Workspace 模块边界。
2. `docs/omr-engine-design.md`：OMR 引擎详细设计。
3. `docs/answer-sheet-template-design.md`：答题卡模板系统设计。
4. `docs/ocr-runtime-design.md`：OCR Runtime 接口设计。
5. `docs/model-plugin-design.md`：模型插件机制设计。
6. `docs/api-design.md`：HTTP/gRPC API 详细设计。
7. `docs/deployment-design.md`：CPU/GPU/私有化部署设计。
8. `docs/enterprise-boundary.md`：开源版与企业版能力边界。
9. `docs/ai-grading-design.md`：AI 阅卷扩展架构。

## 17. 当前落地建议

建议下一步按以下顺序推进：

1. 扩展 README，使项目定位、能力范围和路线图对外清晰。
2. 建立 Rust Workspace 和基础模块。
3. 优先实现 `fusion-core`、`omr-engine`、`answer-sheet-engine`。
4. 定义答题卡模板 JSON Schema。
5. 准备样例答题卡图片和回归测试。
6. 提供第一个 OMR CLI 或 HTTP Demo。
7. 再接入 OCR Runtime 和后端适配。

这一路径能最快形成 EduFusion 的可运行核心能力，并保持未来向 OCR、VLM、LLM、ASR、视频理解和企业能力扩展的架构空间。
