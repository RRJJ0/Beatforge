import { describe, expect, it } from 'vitest'
import { compatibleLora } from '../loraCompatibility'

describe('LoRA compatibility', () => {
  it('only offers each official adapter with its pinned base family', () => {
    for (const suffix of ['2025', 'kroytz']) {
      expect(compatibleLora(`mapperatorinator-v30-lora-${suffix}`, 'mapperatorinator-v30-standard')).toBe(true)
      expect(compatibleLora(`mapperatorinator-v30-lora-${suffix}`, 'mapperatorinator-v31-standard')).toBe(false)
    }
    for (const suffix of ['voxell', 'kroytz']) {
      expect(compatibleLora(`mapperatorinator-v32-lora-${suffix}`, 'mapperatorinator-v32-standard')).toBe(true)
      expect(compatibleLora(`mapperatorinator-v32-lora-${suffix}`, 'mapperatorinator-v32-mini-standard')).toBe(false)
    }
    expect(compatibleLora('untrusted-lora', 'mapperatorinator-v32-standard')).toBe(false)
  })
})
