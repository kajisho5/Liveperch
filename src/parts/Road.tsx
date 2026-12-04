// The road (docs/design.ja.md chapter 10.2): the unit on the left, a line through the cache, and
// the destination with its mark on the right. Sizes are those of the approved mock-ups
// (docs/design/screens/P1-Calm.png) at 1200 px.
import type { Road as RoadState } from "../types";
import { MarkShape, RoadLine, toneColour } from "./Marks";

interface Props {
  road: RoadState;
  product: string;
  who: string;
  cacheLabel: string;
  /** Only while read and returned. */
  cache: number | null;
  destination: string;
  destinationSub: string;
}

export function Road({ road, product, who, cacheLabel, cache, destination, destinationSub }: Props) {
  const tone = road.tone === "plain" ? "var(--color-mute)" : toneColour[road.tone];
  const fill = toneColour[road.tone];
  return (
    <section className="flex h-[70px] items-end">
      {/* As wide as the mock-ups, and wider for a long product name: the lines give way first. */}
      <div className="min-w-[234px] max-w-[340px] shrink-0 pr-[12px]">
        <p className="m-0 truncate text-[20px] font-semibold leading-[26px]" title={product}>
          {product}
        </p>
        <p className="m-0 mt-[6px] truncate text-[14px] leading-[18px] text-mute" title={who}>
          {who}
        </p>
      </div>
      <Segment grow={158} line={road.into_cache} />
      <div className="w-[280px] shrink-0">
        <div className="flex justify-between pb-[12px] text-[12px] leading-[14px]">
          <span className="text-mute">{cacheLabel}</span>
          <span style={{ color: cache === null ? "var(--color-faint)" : tone }}>{cache === null ? "—" : `${cache} %`}</span>
        </div>
        <div className="relative h-[40px] overflow-hidden rounded-[3px] border border-edge bg-well">
          {cache !== null && (
            <div className="absolute inset-y-0 left-0" style={{ width: `${Math.min(100, cache)}%`, minWidth: cache > 0 ? 2 : 0, background: fill }} />
          )}
        </div>
      </div>
      <Segment grow={134} line={road.out} />
      <svg width={26} height={40} className="shrink-0" aria-hidden>
        <MarkShape mark={road.mark} cx={13} cy={20} />
      </svg>
      <div className="ml-[18px] w-[296px] shrink-0">
        <p className="m-0 truncate text-[20px] font-semibold leading-[26px]" title={destination}>
          {destination}
        </p>
        <p className="m-0 mt-[6px] truncate text-[14px] leading-[18px]" style={{ color: road.tone === "plain" ? "var(--color-mute)" : tone }}>
          {destinationSub}
        </p>
      </div>
    </section>
  );
}

function Segment({ grow, line }: { grow: number; line: RoadState["out"] }) {
  return (
    <svg height={40} className="min-w-[24px]" style={{ flexGrow: grow, flexBasis: 0 }} aria-hidden>
      <RoadLine line={line} x1={0} x2={10000} y={20} />
    </svg>
  );
}
