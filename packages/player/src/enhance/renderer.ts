import type { EnhanceSettings } from "@maggi-stream/core";
import type { Layout } from "./geometry.ts";
import { GpuTimer } from "./gpu-timer.ts";
import { PARAMS_FLOATS, packParams, type FrameParams } from "./params.ts";
import { FIRST_INPUT_BINDING, PASSES, shaderSource, type PassDefinition } from "./passes/index.ts";
import { assignTextures, buildPlan, type PassFormat, type PassId, type PlanStep } from "./plan.ts";

interface CompiledStep {
  pipeline: GPURenderPipeline;
  /** `null` for the import pass, whose video frame changes every time. */
  bindGroup: GPUBindGroup | null;
  attachment: GPURenderPassColorAttachment;
  descriptor: GPURenderPassDescriptor;
}

interface CompiledPlan {
  key: string;
  layout: Layout;
  steps: CompiledStep[];
  textures: GPUTexture[];
}

const BLACK = { r: 0, g: 0, b: 0, a: 1 };

const pipelineKey = ({ pass, format }: PlanStep): string => `${pass}:${format}`;

/** Runs a render plan on the GPU and keeps every resource that can be reused. */
export class Renderer {
  readonly #device: GPUDevice;
  readonly #canvas: HTMLCanvasElement;
  readonly #context: GPUCanvasContext;
  readonly #canvasFormat = navigator.gpu.getPreferredCanvasFormat();
  readonly #sampler: GPUSampler;
  readonly #uniforms: GPUBuffer;
  readonly #params = new Float32Array(PARAMS_FLOATS);
  readonly #pipelines = new Map<string, GPURenderPipeline>();
  readonly #compiling = new Map<string, Promise<void>>();
  readonly #layouts = new Map<string, GPUBindGroupLayout>();
  readonly #timer: GpuTimer | null;
  #plan: CompiledPlan | null = null;
  #frame: { texture: GPUExternalTexture; bindGroup: GPUBindGroup } | null = null;

  constructor(device: GPUDevice, canvas: HTMLCanvasElement, onGpuTime: (milliseconds: number) => void) {
    const context = canvas.getContext("webgpu");
    if (!context) throw new Error("The canvas has no WebGPU context.");
    this.#device = device;
    this.#canvas = canvas;
    this.#context = context;
    context.configure({ device, format: this.#canvasFormat, alphaMode: "opaque", colorSpace: "srgb" });
    this.#sampler = device.createSampler({ magFilter: "linear", minFilter: "linear" });
    this.#uniforms = device.createBuffer({
      size: this.#params.byteLength, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
    });
    this.#timer = device.features.has("timestamp-query") ? new GpuTimer(device, onGpuTime) : null;
  }

  get measuresGpuTime(): boolean {
    return this.#timer !== null;
  }

  /** Layout of the plan that is on screen. */
  get layout(): Layout | null {
    return this.#plan?.layout ?? null;
  }

  /**
   * Switches to the passes for these settings. Returns a promise while shaders
   * still compile; until then the previous plan stays usable.
   */
  prepare(settings: EnhanceSettings, layout: Layout): Promise<void> | null {
    const steps = buildPlan(settings, layout);
    const key = JSON.stringify([steps, layout.display]);
    if (this.#plan?.key === key) return null;
    const missing = steps.filter((step) => !this.#pipelines.has(pipelineKey(step)));
    if (missing.length > 0) return Promise.all(missing.map((step) => this.#compile(step))).then(() => undefined);
    this.#commit(key, steps, layout);
    return null;
  }

  render(video: HTMLVideoElement, settings: EnhanceSettings, frame: FrameParams): void {
    const plan = this.#plan;
    if (!plan) return;
    const { canvas } = plan.layout;
    if (this.#canvas.width !== canvas.width || this.#canvas.height !== canvas.height) {
      this.#canvas.width = canvas.width;
      this.#canvas.height = canvas.height;
    }
    packParams(this.#params, settings, plan.layout, frame);
    this.#device.queue.writeBuffer(this.#uniforms, 0, this.#params);

    const encoder = this.#device.createCommandEncoder();
    const importGroup = this.#importFrame(video);
    const last = plan.steps.length - 1;
    plan.steps.forEach((step, index) => {
      if (index === last) step.attachment.view = this.#context.getCurrentTexture().createView();
      const pass = encoder.beginRenderPass(step.descriptor);
      if (index === last) {
        const { x, y, width, height } = plan.layout.display;
        pass.setViewport(x, y, width, height, 0, 1);
      }
      pass.setPipeline(step.pipeline);
      pass.setBindGroup(0, step.bindGroup ?? importGroup);
      pass.draw(3);
      pass.end();
    });
    const readback = this.#timer?.resolve(encoder);
    this.#device.queue.submit([encoder.finish()]);
    if (readback) void this.#timer?.read(readback);
  }

  /** Frees the textures but keeps the compiled pipelines for the next start. */
  release(): void {
    this.#plan?.textures.forEach((texture) => texture.destroy());
    this.#plan = null;
    this.#frame = null;
  }

  destroy(): void {
    this.release();
    this.#timer?.destroy();
    this.#uniforms.destroy();
    this.#context.unconfigure();
  }

  #importFrame(video: HTMLVideoElement): GPUBindGroup {
    const texture = this.#device.importExternalTexture({ source: video });
    // Browsers may hand out the same object again for an unchanged frame.
    if (this.#frame?.texture !== texture) {
      this.#frame = { texture, bindGroup: this.#bind(PASSES.import, [texture]) };
    }
    return this.#frame.bindGroup;
  }

  #bind(pass: PassDefinition, inputs: readonly GPUBindingResource[]): GPUBindGroup {
    return this.#device.createBindGroup({
      layout: this.#bindGroupLayout(pass),
      entries: [
        { binding: 0, resource: { buffer: this.#uniforms } },
        { binding: 1, resource: this.#sampler },
        ...inputs.map((resource, index) => ({ binding: FIRST_INPUT_BINDING + index, resource })),
      ],
    });
  }

  #bindGroupLayout(pass: PassDefinition): GPUBindGroupLayout {
    const key = pass.external ? "external" : String(pass.inputs.length);
    let layout = this.#layouts.get(key);
    if (!layout) {
      const visibility = GPUShaderStage.FRAGMENT;
      const inputs: GPUBindGroupLayoutEntry[] = pass.external
        ? [{ binding: FIRST_INPUT_BINDING, visibility, externalTexture: {} }]
        : pass.inputs.map((_, index) => ({ binding: FIRST_INPUT_BINDING + index, visibility, texture: {} }));
      layout = this.#device.createBindGroupLayout({
        entries: [
          { binding: 0, visibility, buffer: {} },
          { binding: 1, visibility, sampler: {} },
          ...inputs,
        ],
      });
      this.#layouts.set(key, layout);
    }
    return layout;
  }

  #compile(step: PlanStep): Promise<void> {
    const key = pipelineKey(step);
    let compiling = this.#compiling.get(key);
    if (!compiling) {
      compiling = this.#createPipeline(step.pass, step.format)
        .then((pipeline) => { this.#pipelines.set(key, pipeline); })
        .finally(() => this.#compiling.delete(key));
      this.#compiling.set(key, compiling);
    }
    return compiling;
  }

  async #createPipeline(id: PassId, format: PassFormat): Promise<GPURenderPipeline> {
    const pass = PASSES[id];
    const module = this.#device.createShaderModule({ label: id, code: shaderSource(pass) });
    try {
      return await this.#device.createRenderPipelineAsync({
        label: id,
        layout: this.#device.createPipelineLayout({ bindGroupLayouts: [this.#bindGroupLayout(pass)] }),
        vertex: { module, entryPoint: "fullscreen" },
        fragment: {
          module,
          entryPoint: "main",
          constants: pass.constants ?? {},
          targets: [{ format: format === "canvas" ? this.#canvasFormat : format }],
        },
      });
    } catch (error) {
      const { messages } = await module.getCompilationInfo();
      const details = messages.map(({ lineNum, message }) => `line ${lineNum}: ${message}`).join("; ");
      throw new Error(`Shader "${id}" failed: ${details || String(error)}`, { cause: error });
    }
  }

  #commit(key: string, steps: readonly PlanStep[], layout: Layout): void {
    const previous = this.#plan;
    const { slots, outputs } = assignTextures(steps);
    const textures = slots.map(({ size, format }) => this.#device.createTexture({
      size, format, usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING,
    }));
    const views = textures.map((texture) => texture.createView());
    const viewOf = (step: number): GPUTextureView => views[outputs[step]!]!;

    const compiled = steps.map((step, index): CompiledStep => {
      const pass = PASSES[step.pass];
      const attachment: GPURenderPassColorAttachment = {
        // The canvas hands out a new view per frame; the first one is a placeholder.
        view: outputs[index] === null ? views[0]! : viewOf(index),
        loadOp: "clear", storeOp: "store", clearValue: BLACK,
      };
      const timestampWrites = index === 0 ? this.#timer?.first
        : index === steps.length - 1 ? this.#timer?.last : undefined;
      return {
        pipeline: this.#pipelines.get(pipelineKey(step))!,
        bindGroup: pass.external ? null : this.#bind(pass, step.inputs.map(viewOf)),
        attachment,
        descriptor: { colorAttachments: [attachment], ...(timestampWrites ? { timestampWrites } : {}) },
      };
    });
    this.#plan = { key, layout, steps: compiled, textures };
    previous?.textures.forEach((texture) => texture.destroy());
  }
}
