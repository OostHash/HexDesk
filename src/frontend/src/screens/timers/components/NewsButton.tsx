import { ExternalLink, Newspaper } from "lucide-react";
import { openExternal } from "../../../api/links";
import { useSaveSettings, useSettings } from "../../../api/settings";
import { countUnseenNews, newestNews, newsSeenFrom, newsTime } from "../../../domain/news";
import type { WorldState, WsNews } from "../../../domain/worldstate.types";
import { Button } from "../../../primitives/actions";
import { Badge, EmptyState, Icon, domainTone } from "../../../primitives/display";
import { Popover } from "../../../primitives/overlay";

function NewsType({ item }: { item: WsNews }) {
  if (item.primeAccess) {
    return (
      <Badge tone="domain" style={domainTone("news-prime")}>
        Prime
      </Badge>
    );
  }
  if (item.stream) {
    return (
      <Badge tone="domain" style={domainTone("news-stream")}>
        Stream
      </Badge>
    );
  }
  if (item.update) {
    return (
      <Badge tone="domain" style={domainTone("news-update")}>
        Update
      </Badge>
    );
  }
  return <Badge>News</Badge>;
}

function NewsRow({ item }: { item: WsNews }) {
  const time = newsTime(item);
  return (
    <li className="border-b border-border/60 last:border-b-0">
      <button
        type="button"
        onClick={() => void openExternal(item.link)}
        className="flex w-full flex-col gap-1 rounded-sm px-2 py-2 text-start hover:bg-hover"
      >
        <span className="text-sm font-semibold break-words">{item.message}</span>
        <span className="flex items-center gap-2 text-xs text-muted">
          {time !== null && (
            <time dateTime={new Date(time).toISOString()}>{new Date(time).toLocaleDateString("en-US", { month: "short", day: "numeric" })}</time>
          )}
          <NewsType item={item} />
          <Icon icon={ExternalLink} size="xs" className="ms-auto" />
          <span className="sr-only">Opens in your browser</span>
        </span>
      </button>
    </li>
  );
}

/** Button with the number of unseen news items that opens the news list. Disabled until there is a worldstate. */
export function NewsButton({ ws, now }: { ws: WorldState | undefined; now: number }) {
  const { data: settings } = useSettings();
  const save = useSaveSettings();
  const news = ws?.news ?? [];
  const seen = newsSeenFrom(settings?.newsSeen);
  const unseen = settings ? countUnseenNews(news, seen, now) : 0;

  return (
    <Popover
      label="News"
      placement="bottom-end"
      className="max-h-96 w-96 overflow-y-auto p-1"
      // Opening and closing both count, so an item that arrives while the list is open is seen too.
      onOpenChange={() => {
        if (unseen > 0) save.mutate({ newsSeen: newestNews(news, seen, now) });
      }}
      trigger={(props) => (
        <Button size="sm" variant="ghost" leadingIcon={Newspaper} disabled={!ws} {...props}>
          <span className="sr-only @3xl:not-sr-only">News</span>
          {unseen > 0 && (
            <Badge tone="accent">
              {unseen}
              <span className="sr-only"> new</span>
            </Badge>
          )}
        </Button>
      )}
    >
      {news.length === 0 ? (
        <EmptyState icon={Newspaper} title="No news right now." />
      ) : (
        <ul aria-label="News" className="flex flex-col">
          {news.map((item) => (
            <NewsRow key={`${item.link}-${String(item.date)}`} item={item} />
          ))}
        </ul>
      )}
    </Popover>
  );
}
