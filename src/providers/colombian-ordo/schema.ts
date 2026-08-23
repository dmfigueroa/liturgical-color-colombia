import { z } from 'zod';

const nullableText = z.union([z.string(), z.null(), z.number()]).optional();

export const cecDaySchema = z
  .object({
    fecha: z.string(),
    tiempo_liturgico: nullableText,
    celebracion: nullableText,
    nombre_celebracion: nullableText,
    colores_dia: nullableText,
    color_1: nullableText,
    color_2: nullableText,
    color_3: nullableText,
    oficio: nullableText,
    misa: nullableText,
    celebracion_santo: z.unknown().optional(),
  })
  .passthrough();

export const cecResponseSchema = z
  .object({
    success: z.literal(true),
    data: z.array(cecDaySchema).min(1),
  })
  .passthrough();

export type CecDayDto = z.infer<typeof cecDaySchema>;
export type CecResponseDto = z.infer<typeof cecResponseSchema>;
