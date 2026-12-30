import { useEffect, useLayoutEffect, useRef, type KeyboardEvent } from "react";

interface MenuAction {
  label: string;
  run: () => void;
  danger?: boolean;
}

interface ContextMenuProps {
  label: string;
  x: number;
  y: number;
  actions: MenuAction[];
  onClose: (restoreFocus?: boolean) => void;
}

export function ContextMenu({ label, x, y, actions, onClose }: ContextMenuProps) {
  const ref = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const menu = ref.current!;
    const inset = 4;
    menu.style.left = `${Math.max(inset, Math.min(x, window.innerWidth - menu.offsetWidth - inset))}px`;
    menu.style.top = `${Math.max(inset, Math.min(y, window.innerHeight - menu.offsetHeight - inset))}px`;
    menu.querySelector("button")?.focus({ preventScroll: true });
  }, [x, y]);

  useEffect(() => {
    const dismiss = () => onClose();
    const outside = (event: PointerEvent) => {
      if (event.target instanceof Node && !ref.current?.contains(event.target)) dismiss();
    };
    window.addEventListener("pointerdown", outside);
    window.addEventListener("scroll", dismiss, true);
    window.addEventListener("resize", dismiss);
    window.addEventListener("blur", dismiss);
    return () => {
      window.removeEventListener("pointerdown", outside);
      window.removeEventListener("scroll", dismiss, true);
      window.removeEventListener("resize", dismiss);
      window.removeEventListener("blur", dismiss);
    };
  }, [onClose]);

  const handleKey = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape" || event.key === "Tab") {
      if (event.key === "Escape") event.preventDefault();
      onClose(true);
      return;
    }
    const buttons = Array.from(event.currentTarget.querySelectorAll("button"));
    const index = buttons.findIndex((button) => button === document.activeElement);
    let next: number;
    switch (event.key) {
      case "ArrowDown": next = (index + 1) % buttons.length; break;
      case "ArrowUp": next = (index + buttons.length - 1) % buttons.length; break;
      case "Home": next = 0; break;
      case "End": next = buttons.length - 1; break;
      default: return;
    }
    event.preventDefault();
    buttons[next]?.focus();
  };

  return (
    <div ref={ref} className="context-menu" role="menu" aria-label={label} onKeyDown={handleKey}
      onContextMenu={(event) => event.preventDefault()}>
      {actions.map(({ label, run, danger }) => (
        <button key={label} type="button" role="menuitem" tabIndex={-1} className={danger ? "danger" : undefined}
          onClick={() => { onClose(true); run(); }}>
          {label}
        </button>
      ))}
    </div>
  );
}
