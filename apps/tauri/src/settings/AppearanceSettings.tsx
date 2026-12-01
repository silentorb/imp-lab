/** Lab's built-in Appearance settings page (theme and other UI customization). */

import { SegmentedControl, Stack, Text, useMantineColorScheme } from "@mantine/core";

export const APPEARANCE_PAGE_ID = "appearance";

export function AppearanceSettings() {
  const { colorScheme, setColorScheme } = useMantineColorScheme();
  return (
    <Stack gap={4}>
      <Text size="sm" fw={500}>
        Theme
      </Text>
      <SegmentedControl
        size="xs"
        style={{ alignSelf: "flex-start" }}
        value={colorScheme === "auto" ? "dark" : colorScheme}
        onChange={(value) => setColorScheme(value === "light" ? "light" : "dark")}
        data={[
          { label: "Dark", value: "dark" },
          { label: "Light", value: "light" },
        ]}
      />
    </Stack>
  );
}
