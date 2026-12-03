import { BookOpen, BookMarked, Layers, Languages, Library, ListChecks, Settings, SpellCheck, PanelLeftClose, PanelLeftOpen } from 'lucide-react';
import type { Messages } from './content';
import { useLayoutEffect, useRef, useState } from 'react';
import { Button } from './components/ui/button';

const icons = [BookOpen, SpellCheck, BookMarked, Layers, Library, Languages, ListChecks, Settings] as const;
const groups = [[0, 1, 5], [2, 3], [4, 6]] as const;

interface NavigationProps {
  readonly text: Messages;
  readonly selected: number;
  readonly collapsed: boolean;
  readonly disabled?: boolean;
  readonly onSelect: (page: number) => void;
  readonly onToggle: () => void;
}

export function Navigation({ text, selected, collapsed, disabled, onSelect, onToggle }: NavigationProps) {
  const ToggleIcon = collapsed ? PanelLeftOpen : PanelLeftClose;
  const toggleLabel = collapsed ? text.expand : text.collapse;
  const nav = useRef<HTMLElement>(null), [offset, setOffset] = useState(0);
  useLayoutEffect(() => {
    const button = nav.current?.querySelector<HTMLButtonElement>('[aria-current="page"]');
    if (button) setOffset(button.offsetTop);
  }, [selected, collapsed, text]);
  const item = (index: number) => {
    const Icon = icons[index], label = text.modules[index];
    return <Button key={index} variant="ghost" title={label} aria-label={label} disabled={disabled} data-page={index}
      aria-current={selected === index ? 'page' : undefined} onClick={() => onSelect(index)}>
      <Icon size={19} aria-hidden="true" /><span className="nav-label">{label}</span>
    </Button>;
  };
  return <aside className="sidebar">
    <div className="brand"><span className="brand-mark" aria-hidden="true">L.</span>
      <div className="brand-copy"><strong>Lexique</strong><span>{text.subtitle}</span></div>
    </div>
    <Button className="nav-toggle" variant="ghost" aria-label={toggleLabel} title={toggleLabel} disabled={disabled} onClick={onToggle}>
      <ToggleIcon size={18} aria-hidden="true" /><span className="nav-label">{toggleLabel}</span>
    </Button>
    <nav ref={nav} aria-label={text.subtitle}>
      <span className="nav-active" aria-hidden="true" style={{ transform: `translateY(${offset}px)`, opacity: selected === 7 ? 0 : 1 }} />
      {groups.map((pages, index) => <div className="nav-group" key={index}><p className="nav-group-title">{text.navigationGroups[index]}</p>{pages.map(item)}</div>)}
    </nav>
    {item(7)}
  </aside>;
}
