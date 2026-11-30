/** Sides, as packed in bits 0–7 of an agent's style and bits 16–23 of a squad's info. */
export const Side = { Defender: 0, Attacker: 1 } as const;
export type Side = (typeof Side)[keyof typeof Side];
