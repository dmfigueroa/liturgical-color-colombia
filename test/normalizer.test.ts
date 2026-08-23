import { describe, expect, it } from 'vitest';
import { normalizeColors } from '../src/providers/colombian-ordo/normalizer.ts';
import { detectEveningTransition } from '../src/providers/colombian-ordo/first-vespers.ts';

describe('liturgical color normalization', () => {
  it.each([
    ['Verde', 'green'],
    ['Blanco', 'white'],
    ['Rojo', 'red'],
    ['Morado', 'violet'],
    ['Rosa', 'rose'],
    ['Negro', 'black'],
    ['Azul', 'unknown'],
  ] as const)('normalizes %s', (source, primary) => {
    expect(normalizeColors(source)).toEqual({
      primary,
      alternatives: [],
      sourceLabel: source,
    });
  });

  it('separates the primary color from alternatives', () => {
    expect(normalizeColors('Verde o Blanco')).toEqual({
      primary: 'green',
      alternatives: ['white'],
      sourceLabel: 'Verde o Blanco',
    });
  });
});

describe('First Vespers detection', () => {
  it('detects tolerant HTML text', () => {
    expect(
      detectEveningTransition(
        '<p>De la Memoria; Salt. 4ª semana<br>\n PRIMERAS VÍSPERAS del domingo.</p>',
      ),
    ).toEqual({
      transitionsToNextDay: true,
      reason: 'first-vespers',
    });
  });

  it('does not infer a transition from an ordinary office', () => {
    expect(
      detectEveningTransition('<p>Oficio ferial; Salt. 4ª semana</p>'),
    ).toEqual({
      transitionsToNextDay: false,
      reason: null,
    });
  });
});
