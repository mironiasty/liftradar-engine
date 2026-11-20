// Bind groups for the shared shaders (shared/shaders, generated/shaders.ts): a program's one bind
// group, laid out from its generated layout, every resource seen by both stages, so the same group
// serves each of its entry points.
import type { ShaderBinding } from './generated/shaders.ts';

export function bindGroupLayout(device: GPUDevice, layout: readonly ShaderBinding[]): GPUBindGroupLayout {
  return device.createBindGroupLayout({
    entries: layout.map(({ binding, kind }) => {
      const visibility = GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT;
      if (kind === 'uniform') return { binding, visibility, buffer: { type: 'uniform' } };
      if (kind === 'sampler') return { binding, visibility, sampler: { type: 'filtering' } };
      return { binding, visibility, texture: { sampleType: kind === 'texture' ? 'float' : 'unfilterable-float' } };
    }),
  });
}

/** The group with each resource of `layout` by its name. */
export function bindGroup(
  device: GPUDevice,
  bgl: GPUBindGroupLayout,
  layout: readonly ShaderBinding[],
  resources: Record<string, GPUBindingResource>,
): GPUBindGroup {
  return device.createBindGroup({
    layout: bgl,
    entries: layout.map(({ binding, name }) => {
      const resource = resources[name];
      if (!resource) throw new Error(`no resource for the shader's ${name}`);
      return { binding, resource };
    }),
  });
}

/** A uniform buffer the size of a generated struct's data. */
export function uniformBuffer(device: GPUDevice, data: ArrayBuffer): GPUBuffer {
  return device.createBuffer({ size: data.byteLength, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
}

/** How many texels wide a data texture is; rows follow (the phones' DATA_WIDTH). */
export const DATA_WIDTH = 1024;

/** vec4s as an rgba32float texture, DATA_WIDTH a row, read texel by texel (shared/shaders/runs.wgsl). */
export function dataTexture(device: GPUDevice, vec4s: Float32Array): GPUTexture {
  const texels = Math.max(1, vec4s.length / 4);
  const width = Math.min(texels, DATA_WIDTH);
  const rows = Math.ceil(texels / width);
  const padded = new Float32Array(width * rows * 4);
  padded.set(vec4s);
  const texture = device.createTexture({
    size: [width, rows],
    format: 'rgba32float',
    usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
  });
  device.queue.writeTexture({ texture }, padded, { bytesPerRow: width * 16 }, [width, rows]);
  return texture;
}
