export type Palette = {
  colour_space: string;
  pixel_count: number;
  visible_pixels: number;
  colours: { rgb: number[]; hex: string; weight_percent: number }[];
};
