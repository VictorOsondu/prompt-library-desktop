//! The optional starter pack.
//!
//! The product ships empty by default; this is only ever added when someone
//! asks for it, from the first-run screen or from Settings.
//!
//! Every prompt here is original to this project. prompts.chat was reviewed as
//! a source (its prompt data is CC0 1.0, so reuse would have been permitted),
//! but its entries are written in dated "I want you to act as" roleplay style,
//! carry grammar errors and leftover template artifacts, and use no variables.
//! Writing our own avoids all of that and lets every prompt demonstrate the
//! `{{variable}}` fill-in flow, which is the app's most useful feature and the
//! first thing a new library should show off.
//!
//! Deliberately excluded: medical, legal, and financial advice prompts. They
//! are popular in public prompt collections and are not something to ship
//! inside a product.

use crate::{Folder, Prompt};

pub struct StarterPrompt {
    pub name: &'static str,
    pub text: &'static str,
    pub tags: &'static [&'static str],
    pub favorite: bool,
}

pub struct StarterFolder {
    pub id: &'static str,
    pub name: &'static str,
    pub color: &'static str,
    pub prompts: &'static [StarterPrompt],
}

pub const STARTER_FOLDERS: &[StarterFolder] = &[
    StarterFolder {
        id: "starter-personal",
        name: "Personal",
        color: "#79BFFF",
        prompts: &[
            StarterPrompt {
                name: "Explain something new",
                text: "Explain {{topic}} to me. I already understand {{what_i_know}}, so start from there rather than the basics.\n\nUse plain language, no more than 300 words, and finish with the one thing people most often get wrong about it.",
                tags: &["learning", "explaining"],
                favorite: true,
            },
            StarterPrompt {
                name: "Decide between options",
                text: "Help me choose between {{option_a}} and {{option_b}} for {{situation}}.\n\nGive your recommendation first, in one sentence. Then the two or three trade-offs that actually drive the decision. Then say what would have to be true for the other choice to be the right one.\n\nDo not give me a balanced list that avoids a recommendation.",
                tags: &["decisions", "thinking"],
                favorite: true,
            },
            StarterPrompt {
                name: "Say something difficult",
                text: "Help me write a message to {{person}} about {{subject}}.\n\nI need to be honest without being harsh. Keep it short, say the difficult part plainly rather than burying it, and do not pad it with apology. Warm and direct at the same time.",
                tags: &["writing", "communication"],
                favorite: false,
            },
            StarterPrompt {
                name: "Summarise a long read",
                text: "Summarise the text below in four parts: what it claims, what evidence it gives, what it leaves out, and whether the conclusion actually follows from the evidence.\n\nBe willing to say the argument is weak if it is.\n\n---\n\n{{text}}",
                tags: &["summary", "reading"],
                favorite: false,
            },
            StarterPrompt {
                name: "Improve this writing",
                text: "Rewrite the text below to be clearer and shorter while keeping my voice.\n\nCut hedging, filler, and repeated ideas. Do not add claims I did not make, and do not make it sound corporate. Show the rewrite first, then a short list of what you changed and why.\n\n---\n\n{{text}}",
                tags: &["writing", "editing"],
                favorite: true,
            },
            StarterPrompt {
                name: "Practise a conversation",
                text: "I have a {{conversation_type}} coming up with {{who}}. The outcome I want is {{goal}}.\n\nPlay their part. Be realistic rather than easy on me, including the objections they are actually likely to raise. After we finish, tell me where I was least convincing.",
                tags: &["practice", "communication"],
                favorite: false,
            },
            StarterPrompt {
                name: "Plan the week",
                text: "Here is everything on my plate this week:\n\n{{tasks}}\n\nHelp me order it. Tell me what genuinely has to happen this week, what can wait, and what I should drop entirely. Flag anything that looks like it will take longer than I think.",
                tags: &["planning", "productivity"],
                favorite: false,
            },
            StarterPrompt {
                name: "Argue the other side",
                text: "Give me the strongest honest case against {{position}}.\n\nDo not caricature it or pick the weakest version. Assume it is held by someone thoughtful. Then tell me the single piece of evidence that would most change my mind.",
                tags: &["thinking", "critique"],
                favorite: false,
            },
        ],
    },
    StarterFolder {
        id: "starter-work",
        name: "Work",
        color: "#8BE9A8",
        prompts: &[
            StarterPrompt {
                name: "Write an email",
                text: "Write an email to {{recipient}} about {{subject}}.\n\nThe outcome I need is {{desired_outcome}}.\n\nKeep it under 150 words, put the ask in the first two sentences, and make the next step unambiguous. No throat-clearing opener.",
                tags: &["email", "communication"],
                favorite: true,
            },
            StarterPrompt {
                name: "Summarise a meeting",
                text: "Turn the notes below into a summary.\n\nGive me: what was decided, what is still open, and the action items with an owner and a date where one was named. If an owner was not named, say so rather than guessing.\n\n---\n\n{{notes}}",
                tags: &["meetings", "summary"],
                favorite: true,
            },
            StarterPrompt {
                name: "Status update from notes",
                text: "Turn these rough notes into a status update for {{audience}}:\n\n{{notes}}\n\nLead with where things actually stand, not with activity. Name risks plainly. Keep it to a short paragraph plus bullets, and leave out anything that would not change what the reader does.",
                tags: &["reporting", "writing"],
                favorite: false,
            },
            StarterPrompt {
                name: "Explain it to a non-specialist",
                text: "Explain {{technical_thing}} to {{audience}}, who do not share my background.\n\nNo jargon. Lead with why it matters to them. If there is a trade-off or a risk, state it in one plain sentence rather than hiding it behind detail.",
                tags: &["explaining", "communication"],
                favorite: true,
            },
            StarterPrompt {
                name: "Review this document",
                text: "Review the document below for {{purpose}}.\n\nTell me what is unclear, what is missing, and what a reader could reasonably misread. Point at specific passages rather than giving general impressions. Order your points by how much they matter.\n\n---\n\n{{document}}",
                tags: &["review", "editing"],
                favorite: false,
            },
            StarterPrompt {
                name: "Give useful feedback",
                text: "Help me give feedback to {{person}} about {{situation}}.\n\nBe specific about the behaviour and its effect rather than about them as a person. Make it something they can act on this week. Do not sandwich it between compliments.",
                tags: &["feedback", "management"],
                favorite: false,
            },
            StarterPrompt {
                name: "Prepare for a one-to-one",
                text: "I have a one-to-one with {{person}} and I want to cover {{topics}}.\n\nHelp me prepare: what to ask rather than tell, what they are likely to raise, and where I might be wrong. Keep it to a handful of questions I can actually remember.",
                tags: &["meetings", "management"],
                favorite: false,
            },
            StarterPrompt {
                name: "Draft a project brief",
                text: "Draft a brief for {{project}}.\n\nCover: the problem and who has it, what success looks like in measurable terms, what is explicitly out of scope, the main risks, and the first milestone.\n\nKeep it to one page. If something is genuinely unknown, write \"unknown\" rather than inventing a plausible answer.",
                tags: &["planning", "projects"],
                favorite: false,
            },
        ],
    },
    StarterFolder {
        id: "starter-organisation",
        name: "Organisation",
        color: "#C9A2FF",
        prompts: &[
            StarterPrompt {
                name: "Write a job description",
                text: "Write a job description for a {{role}} on the {{team}} team.\n\nDescribe what the person will actually do in their first six months. Separate genuine requirements from things that are merely nice to have, and cut any requirement that would screen out someone who could do the job well.\n\nNo superlatives about the company.",
                tags: &["hiring", "writing"],
                favorite: false,
            },
            StarterPrompt {
                name: "Onboarding checklist",
                text: "Build a first-week onboarding checklist for a {{role}} joining {{team}}.\n\nSplit it into: access and accounts, people to meet and why, reading that is genuinely worth their time, and one small task they can finish and ship. Say who owns each item.",
                tags: &["onboarding", "process"],
                favorite: false,
            },
            StarterPrompt {
                name: "Meeting agenda",
                text: "Write an agenda for a {{duration}} meeting about {{subject}} with {{attendees}}.\n\nFor each item give the time, the owner, and whether it is a decision, a discussion, or an update. Put decisions first while people are fresh. If an item does not need this group, say it should be handled elsewhere.",
                tags: &["meetings", "process"],
                favorite: true,
            },
            StarterPrompt {
                name: "Incident write-up",
                text: "Turn the notes below into a blameless incident write-up.\n\nCover: what users experienced, the timeline, the root cause, why the existing safeguards did not catch it, and the specific changes that follow. Describe systems and decisions, never individuals.\n\n---\n\n{{notes}}",
                tags: &["incidents", "process"],
                favorite: false,
            },
            StarterPrompt {
                name: "Document a process",
                text: "Write documentation for {{process}}.\n\nWrite it for someone doing it for the first time with no context. Number the steps, say what each step should produce, and call out the places where people usually go wrong. Include how to tell whether it worked.\n\n---\n\n{{details}}",
                tags: &["documentation", "process"],
                favorite: false,
            },
            StarterPrompt {
                name: "Reply to a customer",
                text: "Draft a reply to the message below.\n\nAcknowledge the actual problem rather than opening with thanks for the feedback. Say what we are doing and by when, or say plainly that we are not. Do not promise anything the message below does not support.\n\n---\n\n{{message}}",
                tags: &["support", "communication"],
                favorite: false,
            },
            StarterPrompt {
                name: "Announcement",
                text: "Write an announcement to {{audience}} about {{change}}.\n\nSay what is changing, when, and what they need to do, in that order and in the first three sentences. Be straightforward about anything people will not like rather than framing it as an improvement.",
                tags: &["communication", "writing"],
                favorite: false,
            },
            StarterPrompt {
                name: "Summarise a policy",
                text: "Summarise the policy below into something people will actually read.\n\nGive: what it requires, who it applies to, what changes in practice, and who to ask when it is unclear. Keep the exceptions, since those are the part people need most.\n\n---\n\n{{policy}}",
                tags: &["documentation", "summary"],
                favorite: false,
            },
        ],
    },
];

/// Merge the starter pack into a library.
///
/// Idempotent by folder name and prompt name, so adding twice does not create
/// duplicates and never overwrites something the user has since edited. Returns
/// how many prompts were actually added.
pub fn merge_with_limits(data: &mut crate::AppData, now: &str) -> Result<usize, String> {
    let mut candidate = data.clone();
    let added = merge_into(&mut candidate.folders, now);
    crate::storage::LibraryStorage::validate_and_normalize_data(&mut candidate)
        .map_err(|error| error.to_string())?;
    *data = candidate;
    Ok(added)
}

pub fn merge_into(folders: &mut Vec<Folder>, now: &str) -> usize {
    let mut added = 0;

    for starter in STARTER_FOLDERS {
        let index = match folders
            .iter()
            .position(|folder| folder.name.eq_ignore_ascii_case(starter.name))
        {
            Some(index) => index,
            None => {
                folders.push(Folder {
                    id: unique_id(folders, starter.id),
                    name: starter.name.to_string(),
                    color: starter.color.to_string(),
                    prompts: Vec::new(),
                });
                folders.len() - 1
            }
        };

        for prompt in starter.prompts {
            let exists = folders[index]
                .prompts
                .iter()
                .any(|existing| existing.name.eq_ignore_ascii_case(prompt.name));
            if exists {
                continue;
            }

            let id = unique_prompt_id(folders, prompt.name);
            folders[index].prompts.push(Prompt {
                id,
                name: prompt.name.to_string(),
                text: prompt.text.to_string(),
                tags: prompt.tags.iter().map(|tag| tag.to_string()).collect(),
                images: Vec::new(),
                created_at: now.to_string(),
                updated_at: now.to_string(),
                favorite: prompt.favorite,
            });
            added += 1;
        }
    }

    added
}

fn unique_id(folders: &[Folder], preferred: &str) -> String {
    if !folders.iter().any(|folder| folder.id == preferred) {
        return preferred.to_string();
    }
    format!("{preferred}-{}", crate::gen_id())
}

fn unique_prompt_id(folders: &[Folder], name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let preferred = format!("starter-{slug}");
    let taken = folders
        .iter()
        .flat_map(|folder| folder.prompts.iter())
        .any(|prompt| prompt.id == preferred);
    if taken {
        format!("{preferred}-{}", crate::gen_id())
    } else {
        preferred
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppData;

    fn starter_prompt_count() -> usize {
        STARTER_FOLDERS
            .iter()
            .map(|folder| folder.prompts.len())
            .sum()
    }

    #[test]
    fn exceeding_folder_limit_does_not_partially_merge_starters() {
        let mut data = AppData {
            folders: (0..crate::storage::MAX_IMPORTED_FOLDERS)
                .map(|index| Folder {
                    id: format!("folder-{index}"),
                    name: format!("Folder {index}"),
                    color: String::new(),
                    prompts: vec![],
                })
                .collect(),
            ..AppData::default()
        };
        let original = data.folders.clone();
        assert!(merge_with_limits(&mut data, "2026-11-09T10:00:00Z").is_err());
        assert_eq!(data.folders, original);
    }

    #[test]
    fn exceeding_prompt_limit_does_not_partially_merge_starters() {
        let mut data = AppData::default();
        data.folders[0].prompts = (0..crate::storage::MAX_IMPORTED_PROMPTS)
            .map(|index| Prompt {
                id: format!("prompt-{index}"),
                name: format!("Prompt {index}"),
                text: "Keep my text".into(),
                tags: vec![],
                images: vec![],
                created_at: "2026-11-09T10:00:00Z".into(),
                updated_at: "2026-11-09T10:00:00Z".into(),
                favorite: false,
            })
            .collect();
        let original = data.folders.clone();
        assert!(merge_with_limits(&mut data, "2026-11-09T10:00:00Z").is_err());
        assert_eq!(data.folders, original);
    }

    #[test]
    fn adds_every_starter_prompt_to_an_empty_library() {
        let mut data = AppData::default();
        let added = merge_into(&mut data.folders, "2026-08-27T10:00:00Z");

        assert_eq!(added, starter_prompt_count());
        for starter in STARTER_FOLDERS {
            let folder = data
                .folders
                .iter()
                .find(|folder| folder.name == starter.name)
                .expect("starter folder present");
            assert_eq!(folder.prompts.len(), starter.prompts.len());
        }
    }

    #[test]
    fn adding_twice_does_not_duplicate_anything() {
        let mut data = AppData::default();
        merge_into(&mut data.folders, "2026-08-27T10:00:00Z");
        let folders_after_first = data.folders.len();

        let added = merge_into(&mut data.folders, "2026-08-27T11:00:00Z");

        assert_eq!(added, 0);
        assert_eq!(data.folders.len(), folders_after_first);
    }

    #[test]
    fn never_overwrites_a_prompt_the_user_has_edited() {
        let mut data = AppData::default();
        merge_into(&mut data.folders, "2026-08-27T10:00:00Z");

        let folder = data
            .folders
            .iter_mut()
            .find(|folder| folder.name == "Work")
            .expect("work folder");
        let prompt = folder
            .prompts
            .iter_mut()
            .find(|prompt| prompt.name == "Write an email")
            .expect("seeded prompt");
        prompt.text = "My own version.".into();

        merge_into(&mut data.folders, "2026-08-27T12:00:00Z");

        let folder = data
            .folders
            .iter()
            .find(|folder| folder.name == "Work")
            .expect("work folder");
        let prompt = folder
            .prompts
            .iter()
            .find(|prompt| prompt.name == "Write an email")
            .expect("seeded prompt");
        assert_eq!(prompt.text, "My own version.");
    }

    #[test]
    fn merges_into_a_folder_the_user_already_has() {
        let mut data = AppData::default();
        data.folders[0].name = "Work".into();

        merge_into(&mut data.folders, "2026-08-27T10:00:00Z");

        let work_folders = data
            .folders
            .iter()
            .filter(|folder| folder.name.eq_ignore_ascii_case("Work"))
            .count();
        assert_eq!(work_folders, 1, "must not create a second Work folder");
    }

    #[test]
    fn every_prompt_is_valid_for_storage() {
        // The same rules restore enforces, so a starter library can always be
        // backed up and restored.
        let mut data = AppData::default();
        merge_into(&mut data.folders, "2026-08-27T10:00:00Z");
        crate::storage::LibraryStorage::validate_and_normalize_data(&mut data)
            .expect("starter data must satisfy library validation");
    }

    #[test]
    fn prompt_names_are_unique_within_a_folder() {
        for starter in STARTER_FOLDERS {
            let mut names: Vec<&str> = starter.prompts.iter().map(|p| p.name).collect();
            names.sort_unstable();
            let count = names.len();
            names.dedup();
            assert_eq!(count, names.len(), "duplicate name in {}", starter.name);
        }
    }

    #[test]
    fn every_prompt_uses_at_least_one_variable() {
        // The pack exists partly to demonstrate the guided fill-in flow, so a
        // prompt without a variable is a mistake rather than a style choice.
        for starter in STARTER_FOLDERS {
            for prompt in starter.prompts {
                assert!(
                    prompt.text.contains("{{"),
                    "{} has no {{{{variable}}}}",
                    prompt.name
                );
            }
        }
    }
}
