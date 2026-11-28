import { Avatar } from "./Avatar";
import { findCrew } from "./Crew";
import { isLead, seatLook } from "./OrgChart";
import { foldSummary, rowKey } from "./fold";
import { agoLabel, sessionTitle, statusText } from "./tree";
import type { Spot } from "./tree";
import type { CrewMember } from "./types";

/** Element id of a lead's row in the list, so a spotlight card can bring it into view. */
export const leadAnchor = (key: string) => `lead-${key}`;

interface SpotlightProps {
  spots: Spot[];
  crew: { members: CrewMember[]; bodies: string[]; picks: Record<string, string>; pick: (id: string) => void };
  now: number;
  /** Number of computers; with more than one, each card names its own. */
  hosts: number;
}

function reveal(key: string) {
  const el = document.getElementById(leadAnchor(key));
  if (!el) return;
  el.scrollIntoView({ block: "center" });
  el.focus({ preventScroll: true });
}

/** Leads of the teams at work, big, above the list. */
export function Spotlight({ spots, crew, now, hosts }: SpotlightProps) {
  if (spots.length === 0) return null;
  return (
    <section className="spot" aria-labelledby="spot-head">
      <h2 id="spot-head" className="spot-head">
        일하는 팀
      </h2>
      <ul className="spot-list">
        {spots.map(({ project: p, host, top, at }) => {
          const s = p.lead.s;
          const team = p.members.length > 0;
          const m = findCrew(crew.members, s.crew);
          const title = sessionTitle(s).text;
          const name = m ? `${m.displayName} · ${title}` : title;
          const summary = team ? foldSummary(p.members) : [];
          const label = [p.label, statusText(s), ...summary.map((x) => x.text)].join(", ");
          const key = rowKey(p.lead);
          return (
            <li key={key}>
              <button type="button" className={`spot-card is-${top.s.status}`} aria-label={label} title={p.path} onClick={() => reveal(key)}>
                <Avatar id={s.sessionId ?? s.key} status={s.status} size={96} {...seatLook(s, team, crew.members, crew.bodies, crew.picks)} />
                <span className="spot-project">{p.label}</span>
                <span className="spot-name">{name}</span>
                <span className="spot-line">
                  <span className={`status status-${s.status}`}>{statusText(s)}</span>
                  {at > 0 && <span> · {agoLabel(at, now).replace(" 기준", "")}</span>}
                </span>
                {team && (
                  <span className="spot-team">
                    {summary.map((x, i) => (
                      <span key={x.text}>
                        {i > 0 && " · "}
                        <span className={x.status ? `status status-${x.status}` : undefined}>{x.text}</span>
                      </span>
                    ))}
                  </span>
                )}
                {hosts > 1 && <span className="spot-line spot-host">{host.label}</span>}
              </button>
              {isLead(s, team, crew.members) && (
                <button type="button" className="act spot-pick" aria-label={`${p.label} 팀장 아바타 바꾸기`} onClick={() => crew.pick(s.sessionId ?? s.key)}>
                  바꾸기
                </button>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
