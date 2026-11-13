const bases: Record<string, string> = {
  'mapperatorinator-v30-lora-2025': 'mapperatorinator-v30-standard',
  'mapperatorinator-v30-lora-kroytz': 'mapperatorinator-v30-standard',
  'mapperatorinator-v32-lora-voxell': 'mapperatorinator-v32-standard',
  'mapperatorinator-v32-lora-kroytz': 'mapperatorinator-v32-standard',
}

export function compatibleLora(loraId: string, modelId: string): boolean {
  return bases[loraId] === modelId
}
