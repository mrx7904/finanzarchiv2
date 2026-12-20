// The icons of the app: inline SVG on a 20 px grid with a 1.6 stroke in the current text color, so nothing is loaded
// and an icon takes the color of its control. Bodies keep 2.5 off the edge and turn their corners at a radius of 2.
import type { ReactNode, SVGProps } from "react";

const paths = {
  home: (
    <>
      <path d="M3.5 9a2 2 0 0 1 .7-1.5l4.5-3.8a2 2 0 0 1 2.6 0l4.5 3.8a2 2 0 0 1 .7 1.5v6a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2z" />
      <path d="M8 17v-3.5a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1V17" />
    </>
  ),
  inbox: (
    <>
      <path d="M2.5 11.5h3.9a1 1 0 0 1 .9.5l.6 1.2a1 1 0 0 0 .9.5h2.4a1 1 0 0 0 .9-.5l.6-1.2a1 1 0 0 1 .9-.5h3.9" />
      <path d="M2.5 11.5v3a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-3l-2.3-6.7a2 2 0 0 0-1.9-1.3H6.7a2 2 0 0 0-1.9 1.3z" />
    </>
  ),
  checklist: <path d="m2.8 5.6 1.5 1.5 2.7-3M2.8 13.4l1.5 1.5 2.7-3M10.5 5.8h6.7M10.5 13.6h6.7" />,
  document: (
    <>
      <path d="M6.5 2.5h4.7a2 2 0 0 1 1.4.6l2.3 2.3a2 2 0 0 1 .6 1.4v8.7a2 2 0 0 1-2 2h-7a2 2 0 0 1-2-2v-11a2 2 0 0 1 2-2z" />
      <path d="M7.5 10h5M7.5 13.2h3" />
    </>
  ),
  receipt: (
    <>
      <path d="M4.5 17.5v-13a2 2 0 0 1 2-2h7a2 2 0 0 1 2 2v13L12.7 16 10 17.5 7.3 16z" />
      <path d="M7.5 6.8h5M7.5 10.2h3" />
    </>
  ),
  card: (
    <>
      <rect x="2.5" y="4" width="15" height="12" rx="2.5" />
      <path d="M2.5 8.2h15M5.8 12.5h2.4" />
    </>
  ),
  chart: <path d="M3 3.5v11a2 2 0 0 0 2 2h12M7.2 13v-2.5M11 13V6M14.8 13V8.8" />,
  chat: (
    <>
      <path d="M4.5 3.5h11a2 2 0 0 1 2 2V12a2 2 0 0 1-2 2H10l-3.5 3v-3h-2a2 2 0 0 1-2-2V5.5a2 2 0 0 1 2-2z" />
      <path d="M6.3 7.3h7.4M6.3 10.4h4" />
    </>
  ),
  scale: (
    <>
      <path d="M10 3v14M6.5 17h7M4.5 5.5h11" />
      <path d="M4.5 5.5 2.2 11a2.5 2.5 0 0 0 4.6 0zM15.5 5.5 13.2 11a2.5 2.5 0 0 0 4.6 0z" />
    </>
  ),
  gear: (
    <>
      <circle cx="10" cy="10" r="2.3" />
      <path d="M8.1 4.9 8.5 2.5 11.5 2.5 11.9 4.9 13.4 5.8 15.8 4.9 17.3 7.6 15.3 9.1 15.3 10.9 17.3 12.4 15.8 15.1 13.4 14.2 11.9 15.1 11.5 17.5 8.5 17.5 8.1 15.1 6.6 14.2 4.2 15.1 2.7 12.4 4.7 10.9 4.7 9.1 2.7 7.6 4.2 4.9 6.6 5.8z" />
    </>
  ),
  search: (
    <>
      <circle cx="8.8" cy="8.8" r="5.6" />
      <path d="m13 13 4 4" />
    </>
  ),
  plus: <path d="M10 4v12M4 10h12" />,
  chevronDown: <path d="m5.5 7.8 4.5 4.5 4.5-4.5" />,
  chevronRight: <path d="m7.8 5.5 4.5 4.5-4.5 4.5" />,
  back: <path d="M16 10H4.5M9.5 5l-5 5 5 5" />,
  upDown: <path d="M6.5 7.7 10 4.2l3.5 3.5M6.5 12.3l3.5 3.5 3.5-3.5" />,
  check: <path d="m4 10.5 4 4 8-9" />,
  close: <path d="m5.5 5.5 9 9M14.5 5.5l-9 9" />,
  stop: <rect x="5.5" y="5.5" width="9" height="9" rx="2" fill="currentColor" />,
  trash: (
    <>
      <path d="M3.5 5.5h13M7.5 5.5V4.3A1.8 1.8 0 0 1 9.3 2.5h1.4a1.8 1.8 0 0 1 1.8 1.8v1.2" />
      <path d="m5 5.5.7 10.1a2 2 0 0 0 2 1.9h4.6a2 2 0 0 0 2-1.9L15 5.5M10 9v5" />
    </>
  ),
  more: (
    <>
      <circle cx="5" cy="10" r="0.9" fill="currentColor" />
      <circle cx="10" cy="10" r="0.9" fill="currentColor" />
      <circle cx="15" cy="10" r="0.9" fill="currentColor" />
    </>
  ),
  folder: <path d="M2.5 6a2 2 0 0 1 2-2h2.6a2 2 0 0 1 1.5.7l.8.9a2 2 0 0 0 1.5.7h4.6a2 2 0 0 1 2 2v6.2a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2z" />,
  upload: <path d="M10 12.5v-9M6.3 7.2 10 3.5l3.7 3.7M3.5 12.5v2a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2v-2" />,
  send: <path d="M10 16V4M5 9l5-5 5 5" />,
  download: <path d="M10 3.5v9M6.3 8.8l3.7 3.7 3.7-3.7M3.5 12.5v2a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2v-2" />,
  link: (
    <>
      <path d="M8.5 11.5a3 3 0 0 0 4.2 0l2.6-2.6a3 3 0 0 0-4.2-4.2l-.9.9" />
      <path d="M11.5 8.5a3 3 0 0 0-4.2 0l-2.6 2.6a3 3 0 0 0 4.2 4.2l.9-.9" />
    </>
  ),
  mail: (
    <>
      <rect x="2.5" y="4" width="15" height="12" rx="2.5" />
      <path d="m3.2 5.5 5.6 4.6a2 2 0 0 0 2.4 0l5.6-4.6" />
    </>
  ),
  table: (
    <>
      <rect x="2.5" y="3.5" width="15" height="13" rx="2.5" />
      <path d="M2.5 7.8h15M2.5 12.1h15M7.5 7.8v8.7" />
    </>
  ),
  chip: (
    <>
      <rect x="5" y="5" width="10" height="10" rx="2" />
      <path d="M8 2.5V5M12 2.5V5M8 15v2.5M12 15v2.5M2.5 8H5M2.5 12H5M15 8h2.5M15 12h2.5" />
    </>
  ),
  nameField: (
    <>
      <path d="M10 5.5H4.5a2 2 0 0 0-2 2v5a2 2 0 0 0 2 2H10M16.5 5.8a2 2 0 0 1 1 1.7v5a2 2 0 0 1-1 1.7" />
      <path d="M13.2 3.5v13M11.7 3.5h3M11.7 16.5h3" />
    </>
  ),
  tag: (
    <>
      <path d="M3 5a2 2 0 0 1 2-2h4.4a2 2 0 0 1 1.4.6l5.6 5.6a2 2 0 0 1 0 2.8L12 16.4a2 2 0 0 1-2.8 0l-5.6-5.6A2 2 0 0 1 3 9.4z" />
      <circle cx="6.9" cy="6.9" r="0.6" fill="currentColor" />
    </>
  ),
  person: (
    <>
      <circle cx="10" cy="6.3" r="3.3" />
      <path d="M3.8 17c.4-3 2.9-4.8 6.2-4.8s5.8 1.8 6.2 4.8" />
    </>
  ),
  archive: (
    <>
      <rect x="2.5" y="3.5" width="15" height="4.2" rx="1.4" />
      <path d="M4 7.7v6.8a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2V7.7M8 11.2h4" />
    </>
  ),
  power: <path d="M10 2.8V9M6 5.2a6.5 6.5 0 1 0 8 0" />,
  contrast: (
    <>
      <circle cx="10" cy="10" r="7" />
      <path d="M10 3a7 7 0 0 1 0 14z" fill="currentColor" />
    </>
  ),
  info: (
    <>
      <circle cx="10" cy="10" r="7" />
      <path d="M10 9v5" />
      <circle cx="10" cy="6.4" r="0.6" fill="currentColor" />
    </>
  ),
  open: <path d="M8.5 4h-3a2 2 0 0 0-2 2v8.5a2 2 0 0 0 2 2H14a2 2 0 0 0 2-2v-3M11.8 3.2h5v5M16.5 3.5 9.5 10.5" />,
  refresh: <path d="M16.5 10a6.5 6.5 0 1 1-1.9-4.6l1.9 1.8M16.5 3.2v4h-4" />,
} satisfies Record<string, ReactNode>;

export type IconName = keyof typeof paths;

export function Icon({ name, size = 16, className, ...props }: { name: IconName; size?: number } & SVGProps<SVGSVGElement>) {
  return (
    <svg
      className={className ? `shrink-0 ${className}` : "shrink-0"}
      width={size}
      height={size}
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.6}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
      focusable={false}
      {...props}
    >
      {paths[name]}
    </svg>
  );
}
