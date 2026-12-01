/**
 * Settings dialog: Lab's own pages first, then one page per extension settings category, plus
 * the fallback page.
 */

import { useEffect, useMemo, useState, type ReactNode } from "react";
import {
  Chip,
  Group,
  Modal,
  NavLink,
  ScrollArea,
  Select,
  Stack,
  Switch,
  Text,
} from "@mantine/core";
import { useTopic } from "../extensionTopics";
import {
  optionsFromTopic,
  type SettingDecl,
  type SettingsLayout,
  type SettingValues,
} from "./settingsStore";

/** A page Lab itself draws (not declared by an extension), listed before extension pages. */
export type HostSettingsPage = {
  /** Unique among host pages; also accepted as `initialCategory`. */
  id: string;
  title: string;
  content: ReactNode;
};

export type SettingsModalProps = {
  opened: boolean;
  hostPages?: HostSettingsPage[];
  layout: SettingsLayout;
  values: SettingValues;
  /** Host page id or category id to show on open (`null` = first page). */
  initialCategory: string | null;
  onChange: (settingId: string, value: unknown) => void;
  onClose: () => void;
};

function pageKey(categoryId: string | null): string {
  return categoryId ?? "\u0000other";
}

/** Host page keys can't collide with extension category ids. */
function hostKey(id: string): string {
  return `\u0000host:${id}`;
}

function ChoiceField({
  decl,
  value,
  onChange,
}: {
  decl: SettingDecl;
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  const live = useTopic(decl.optionsTopic);
  const options = decl.options ?? optionsFromTopic(live);
  const selected = typeof value === "string" ? value : "";
  const data = options.map((o) => ({ value: o.value, label: o.label }));
  if (selected !== "" && !options.some((o) => o.value === selected)) {
    data.push({ value: selected, label: `${selected} (unavailable)` });
  }
  return (
    <Select
      label={decl.label}
      description={decl.description ?? undefined}
      data={data}
      value={data.some((d) => d.value === selected) ? selected : null}
      allowDeselect={false}
      onChange={(next) => {
        if (next != null) {
          onChange(next);
        }
      }}
    />
  );
}

function MultiChoiceField({
  decl,
  value,
  onChange,
}: {
  decl: SettingDecl;
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  const live = useTopic(decl.optionsTopic);
  const options = decl.options ?? optionsFromTopic(live);
  const selected = Array.isArray(value)
    ? value.filter((v): v is string => typeof v === "string")
    : [];
  const min = decl.minSelected ?? 0;
  return (
    <Stack gap={4}>
      <Text size="sm" fw={500}>
        {decl.label}
      </Text>
      {decl.description ? (
        <Text size="xs" c="dimmed">
          {decl.description}
        </Text>
      ) : null}
      <Chip.Group
        multiple
        value={selected}
        onChange={(next) => {
          if (next.length >= min) {
            // Keep declaration order, not click order.
            const order = options.map((o) => o.value);
            onChange([...next].sort((a, b) => order.indexOf(a) - order.indexOf(b)));
          }
        }}
      >
        <Group gap={4}>
          {options.map((o) => (
            <Chip key={o.value} value={o.value} size="xs">
              {o.label}
            </Chip>
          ))}
        </Group>
      </Chip.Group>
    </Stack>
  );
}

function SettingField({
  decl,
  value,
  onChange,
}: {
  decl: SettingDecl;
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  switch (decl.valueType) {
    case "choice":
      return <ChoiceField decl={decl} value={value} onChange={onChange} />;
    case "multi-choice":
      return <MultiChoiceField decl={decl} value={value} onChange={onChange} />;
    case "boolean":
      return (
        <Switch
          label={decl.label}
          description={decl.description ?? undefined}
          checked={value === true}
          onChange={(event) => onChange(event.currentTarget.checked)}
        />
      );
  }
}

export function SettingsModal({
  opened,
  hostPages = [],
  layout,
  values,
  initialCategory,
  onChange,
  onClose,
}: SettingsModalProps) {
  const nav = useMemo(
    () => [
      ...hostPages.map((p) => ({ key: hostKey(p.id), title: p.title })),
      ...layout.pages.map((p) => ({ key: pageKey(p.categoryId), title: p.title })),
    ],
    [hostPages, layout.pages],
  );
  const [active, setActive] = useState<string>(nav[0]?.key ?? pageKey(null));

  useEffect(() => {
    if (!opened) {
      return;
    }
    const wanted =
      initialCategory == null
        ? undefined
        : (nav.find((n) => n.key === hostKey(initialCategory)) ??
          nav.find((n) => n.key === pageKey(initialCategory)));
    const target = wanted ?? nav[0];
    if (target) {
      setActive(target.key);
    }
  }, [opened, initialCategory, nav]);

  const activeKey = nav.some((n) => n.key === active) ? active : nav[0]?.key;
  const hostPage = hostPages.find((p) => hostKey(p.id) === activeKey);
  const page = hostPage
    ? undefined
    : layout.pages.find((p) => pageKey(p.categoryId) === activeKey);

  return (
    <Modal opened={opened} onClose={onClose} title="Settings" size="xl">
      {nav.length === 0 ? (
        <Text size="sm" c="dimmed">
          No settings. Extension packs can add settings here.
        </Text>
      ) : (
        <Group align="flex-start" wrap="nowrap" gap="md">
          <Stack gap={2} w={180} style={{ flexShrink: 0 }}>
            {nav.map((n) => (
              <NavLink
                key={n.key}
                label={n.title}
                active={n.key === activeKey}
                onClick={() => setActive(n.key)}
              />
            ))}
          </Stack>
          <ScrollArea.Autosize mah={480} style={{ flex: 1 }}>
            <Stack gap="md" pr="sm">
              {hostPage ? (
                hostPage.content
              ) : page?.settings.length ? (
                page.settings.map((decl) => (
                  <SettingField
                    key={decl.id}
                    decl={decl}
                    value={values[decl.id]}
                    onChange={(value) => onChange(decl.id, value)}
                  />
                ))
              ) : (
                <Text size="sm" c="dimmed">
                  Nothing on this page yet.
                </Text>
              )}
            </Stack>
          </ScrollArea.Autosize>
        </Group>
      )}
    </Modal>
  );
}
