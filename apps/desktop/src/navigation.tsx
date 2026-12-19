import { BookOpen, BookMarked, Layers, Languages, Library, ListChecks, Settings, TableProperties } from 'lucide-react';
import type { Messages } from './content';
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { Button } from './components/ui/button';

const icons = [BookOpen, TableProperties, BookMarked, Layers, Library, Languages, ListChecks, Settings] as const;
// Pages 4 (Topics / 主题词汇) and 6 (Practice / 练习) are temporarily hidden (pending); keep indices, icons, and copy intact.
const groups = [[0, 1, 5], [2, 3]] as const;

interface NavigationProps {
  readonly text: Messages;
  readonly selected: number;
  readonly collapsed: boolean;
  readonly disabled?: boolean;
  readonly onSelect: (page: number) => void;
  readonly footer?: ReactNode;
}

export function Navigation({ text, selected, collapsed, disabled, onSelect, footer }: NavigationProps) {
  const nav = useRef<HTMLElement>(null), [offset, setOffset] = useState(0);
  useLayoutEffect(() => {
    const button = nav.current?.querySelector<HTMLButtonElement>('[aria-current="page"]');
    if (button) setOffset(button.offsetTop);
  }, [selected, collapsed, text]);
  const item = (index: number) => {
    const Icon = icons[index], label = text.modules[index];
    const unavailable = index === 4 || index === 6;
    return <Button key={index} variant="ghost" title={label} aria-label={label} disabled={disabled || unavailable} aria-disabled={disabled || unavailable} data-page={index}
      aria-current={selected === index ? 'page' : undefined} onClick={() => onSelect(index)}>
      <Icon size={19} aria-hidden="true" /><span className="nav-label">{label}</span>
    </Button>;
  };
  return <aside className="sidebar">
    <nav ref={nav} aria-label={text.subtitle}>
      <span className="nav-active" aria-hidden="true" style={{ transform: `translateY(${offset}px)`, opacity: selected >= 7 ? 0 : 1 }} />
      {groups.map((pages, index) => <div className="nav-group" key={index}><p className="nav-group-title">{text.navigationGroups[index]}</p>{pages.map(item)}</div>)}
    </nav>
    {footer}{item(7)}
  </aside>;
}
