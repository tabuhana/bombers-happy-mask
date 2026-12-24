// Numbers that go to where they should be by themselves.

export const eased = (at, speed) => ({ at, to: at, speed });

export function step(value, dt) {
  const left = value.to - value.at;
  value.at = Math.abs(left) < 0.0004 ? value.to : value.at + left * (1 - Math.exp(-value.speed * dt));
}

export const is_there = (value) => value.at === value.to;
export const mix = (from, to, share) => from + (to - from) * share;
export const smooth = (from, to, at) => {
  const share = Math.min(1, Math.max(0, (at - from) / (to - from)));
  return share * share * (3 - 2 * share);
};
