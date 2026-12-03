export type MetadataPolicy = {
  authorship: boolean;
  camera: boolean;
  capture_time: boolean;
  location: boolean;
};
export type MetadataReport = {
  total_fields: number;
  has_gps: boolean;
  has_icc_profile: boolean;
  truncated: boolean;
  fields: {
    id: string;
    name: string;
    value: string;
    value_truncated: boolean;
    group: string | null;
    ifd: number;
  }[];
};
