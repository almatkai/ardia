import type { ViewContext } from "ardia/ui";
import { toggleDock } from "ardia/chrome";

const PANEL = "agent.panel";
const ICON =
  "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIxNiIgaGVpZ2h0PSIxNiIgdmlld0JveD0iMCAwIDE2IDE2Ij48cGF0aCBkPSJNOCAxLjVsMS42IDQuMiA0LjQgMS42LTQuNCAxLjZMOCAxMy4xIDYuNCA4LjkgMiA3LjNsNC40LTEuNnoiIGZpbGw9Im5vbmUiIHN0cm9rZT0iIzhlOGU5MyIgc3Ryb2tlLXdpZHRoPSIxLjMiIHN0cm9rZS1saW5lam9pbj0icm91bmQiLz48Y2lyY2xlIGN4PSIxMyIgY3k9IjEyLjgiIHI9IjEuMiIgZmlsbD0iIzhlOGU5MyIvPjwvc3ZnPg==";

export default function AgentButton(_props: {}, cx: ViewContext<{}>) {
  const [hovered, setHovered] = cx.useState<boolean>(false);
  return (
    <div
      class={hovered ? "flex items-center justify-center size-7 rounded-md bg-surface-hover cursor-pointer" : "flex items-center justify-center size-7 rounded-md cursor-pointer"}
      onHover={(event: { hovered: boolean }) => setHovered(event.hovered)}
      onClick={() => {
        toggleDock(PANEL).catch(() => {});
      }}
    >
      <img src={ICON} class="size-4" />
    </div>
  );
}
