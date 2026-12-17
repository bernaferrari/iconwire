import { EditorPreview, InstallOptions } from "../Install";
import { useState } from "react";
import type { MDXContent } from "mdx/types";
import type { StructuredData } from "fumadocs-core/mdx-plugins";
import type { TOCItemType } from "fumadocs-core/toc";
import { FrameworkProvider } from "fumadocs-core/framework";
import { RootProvider } from "fumadocs-ui/provider/base";
import { DocsLayout } from "fumadocs-ui/layouts/docs";
import {
  DocsBody,
  DocsDescription,
  DocsPage,
  DocsTitle,
} from "fumadocs-ui/layouts/docs/page";
import components from "fumadocs-ui/mdx";
import {
  SearchDialog,
  SearchDialogClose,
  SearchDialogContent,
  SearchDialogHeader,
  SearchDialogIcon,
  SearchDialogInput,
  SearchDialogList,
  SearchDialogOverlay,
} from "fumadocs-ui/components/dialog/search";
import type { SharedProps } from "fumadocs-ui/contexts/search";
import {
  BookOpen,
  CodeXml,
  Smartphone,
  Terminal,
  Layers,
  Settings2,
  ArrowRightLeft,
  Origami,
} from "lucide-react";

const pages = import.meta.glob<{
  default: MDXContent;
  toc: TOCItemType[];
  structuredData: StructuredData;
}>("./pages/*.mdx", { eager: true });
function guide(
  slug: string,
  title: string,
  description: string,
  Icon: typeof BookOpen,
) {
  const page = pages["./pages/" + slug + ".mdx"];
  return {
    title,
    description,
    icon: <Icon />,
    url: slug === "index" ? "/docs" : "/docs/" + slug,
    ...page,
  };
}
export const guides = [
  guide(
    "index",
    "Getting started",
    "Add your first Material Symbol to a Flutter or Compose project.",
    BookOpen,
  ),
  guide(
    "vscode",
    "VS Code",
    "Browse symbols and insert them into Dart and Kotlin files.",
    CodeXml,
  ),
  guide(
    "android-studio",
    "Android Studio",
    "Insert Material Symbols into Kotlin code in Android Studio or IntelliJ IDEA.",
    Smartphone,
  ),
  guide(
    "cli",
    "Command line",
    "Install the standalone CLI and preview changes from your terminal.",
    Terminal,
  ),
  guide(
    "flutter",
    "Flutter",
    "Generate local Dart widgets that inherit your icon theme.",
    Origami,
  ),
  guide(
    "compose",
    "Jetpack Compose",
    "Generate Kotlin vectors for Android and Compose Multiplatform.",
    Layers,
  ),
  guide(
    "configuration",
    "Configuration",
    "Choose where IconWire writes files and how it names them.",
    Settings2,
  ),
  guide(
    "migration",
    "Migrate icons",
    "Preview replacements for existing icon references before editing your project.",
    ArrowRightLeft,
  ),
];
const tree = {
  name: "IconWire",
  children: guides.map(({ title, icon, url }) => ({
    type: "page" as const,
    name: title,
    icon,
    url,
  })),
};
const router = {
  push: (url: string) => location.assign(url),
  refresh: () => location.reload(),
};
function Search(props: SharedProps) {
  const [search, setSearch] = useState("");
  const query = search.trim().toLowerCase();
  const items = guides.flatMap(
    ({ title, description, url, structuredData: { headings, contents } }) => {
      const matches = (text: string) => text.toLowerCase().includes(query);
      const section = headings.find(
        (h) =>
          matches(h.content) ||
          contents.some((c) => c.heading === h.id && matches(c.content)),
      );
      const direct = matches(title + " " + description);
      if (!direct && !section && !contents.some((c) => matches(c.content)))
        return [];
      const target = direct || !section ? url : url + "#" + section.id;
      return [
        {
          id: target,
          type: "page" as const,
          content: direct || !section ? title : title + " › " + section.content,
          url: target,
        },
      ];
    },
  );
  return (
    <SearchDialog {...props} search={search} onSearchChange={setSearch}>
      <SearchDialogOverlay />
      <SearchDialogContent>
        <SearchDialogHeader>
          <SearchDialogIcon />
          <SearchDialogInput />
          <SearchDialogClose />
        </SearchDialogHeader>
        <SearchDialogList items={items} />
      </SearchDialogContent>
    </SearchDialog>
  );
}
export function Docs({ path }: { path: string }) {
  const page = guides.find((entry) => entry.url === path);
  if (!page) return <a href="/docs">Back to documentation</a>;
  const Content = page.default;
  return (
    <FrameworkProvider
      usePathname={() => path}
      useParams={() => ({})}
      useRouter={() => router}
    >
      <RootProvider
        theme={{ storageKey: "iconwire-theme", attribute: "class" }}
        search={{ SearchDialog: Search }}
      >
        <DocsLayout
          tree={tree}
          nav={{
            title: (
              <span className="flex items-center gap-2 text-xl font-semibold tracking-tight">
                <img src="/icon.svg?v=3" width="26" height="26" alt="" />
                IconWire
              </span>
            ),
          }}
          themeSwitch={{ mode: "light-dark" }}
          links={[{ text: "Playground", url: "/#playground" }]}
          githubUrl="https://github.com/bernaferrari/iconwire"
        >
          <DocsPage toc={page.toc}>
            <DocsTitle>{page.title}</DocsTitle>
            <DocsDescription>{page.description}</DocsDescription>
            <DocsBody>
              <Content
                components={{ ...components, EditorPreview, InstallOptions }}
              />
            </DocsBody>
          </DocsPage>
        </DocsLayout>
      </RootProvider>
    </FrameworkProvider>
  );
}
