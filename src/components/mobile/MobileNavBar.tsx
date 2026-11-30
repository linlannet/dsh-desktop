import type { ReactNode } from "react";

export default function MobileNavBar({
  title,
  large = false,
  back,
  menu,
  right,
}: {
  title?: string;
  large?: boolean;
  back?: () => void;
  menu?: () => void;
  right?: ReactNode;
}) {
  return (
    <div className={large ? "mobile-nav mobile-nav-large" : "mobile-nav"}>
      {back ? (
        <button type="button" className="mobile-nav-btn" aria-label="返回" onClick={back}>
          ‹
        </button>
      ) : null}
      {menu ? (
        <button type="button" className="mobile-nav-btn" aria-label="打开侧栏" onClick={menu}>
          ☰
        </button>
      ) : null}
      {large ? (
        <div className="mobile-large-title">{title}</div>
      ) : (
        <div className="mobile-nav-title">{title}</div>
      )}
      {right ? <div className="mobile-nav-right">{right}</div> : null}
    </div>
  );
}
