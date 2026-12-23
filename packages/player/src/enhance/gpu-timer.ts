const BYTES = 16;
const READBACK_BUFFERS = 3;

/** Measures the GPU time between the start of the first and the end of the last pass. */
export class GpuTimer {
  readonly first: GPURenderPassTimestampWrites;
  readonly last: GPURenderPassTimestampWrites;
  readonly #querySet: GPUQuerySet;
  readonly #resolved: GPUBuffer;
  readonly #free: GPUBuffer[];
  readonly #all: readonly GPUBuffer[];
  readonly #onResult: (milliseconds: number) => void;

  constructor(device: GPUDevice, onResult: (milliseconds: number) => void) {
    this.#onResult = onResult;
    this.#querySet = device.createQuerySet({ type: "timestamp", count: 2 });
    this.first = { querySet: this.#querySet, beginningOfPassWriteIndex: 0 };
    this.last = { querySet: this.#querySet, endOfPassWriteIndex: 1 };
    this.#resolved = device.createBuffer({
      size: BYTES, usage: GPUBufferUsage.QUERY_RESOLVE | GPUBufferUsage.COPY_SRC,
    });
    this.#all = Array.from({ length: READBACK_BUFFERS }, () =>
      device.createBuffer({ size: BYTES, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ }));
    this.#free = [...this.#all];
  }

  /** Records the readback. Pass the result to `read` after submitting. */
  resolve(encoder: GPUCommandEncoder): GPUBuffer | null {
    const buffer = this.#free.pop();
    if (!buffer) return null;
    encoder.resolveQuerySet(this.#querySet, 0, 2, this.#resolved, 0);
    encoder.copyBufferToBuffer(this.#resolved, 0, buffer, 0, BYTES);
    return buffer;
  }

  async read(buffer: GPUBuffer): Promise<void> {
    try {
      await buffer.mapAsync(GPUMapMode.READ);
    } catch {
      return; // The device was lost or destroyed while waiting.
    }
    const [start = 0n, end = 0n] = new BigUint64Array(buffer.getMappedRange());
    buffer.unmap();
    this.#free.push(buffer);
    // Some drivers reset the counter between passes.
    if (end >= start) this.#onResult(Number(end - start) / 1e6);
  }

  destroy(): void {
    this.#querySet.destroy();
    this.#resolved.destroy();
    for (const buffer of this.#all) buffer.destroy();
  }
}
