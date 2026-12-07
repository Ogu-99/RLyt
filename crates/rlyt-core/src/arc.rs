use std::fmt;
use crate::io::{align, EndianReader, Endianess, EndianWriter};

const MAGIC: u32 = 0x55AA_382D;
const ROOT_OFF: usize = 0x20;

#[derive(Clone, Debug)]
pub enum ArcNode {
    File {
        name: String,
        data: Vec<u8>
    },
    Directory {
        name: String,
        children: Vec<ArcNode>
    }
}

pub struct Arc {
    pub root: ArcNode
}

struct FlatEntry<'a> {
    node: &'a ArcNode,
    name_offset: u32,
    parent_idx: u32,
    end_index: u32,
    data_offset: u32,
}

//
// Implementations
//

impl fmt::Display for Arc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Self::fmt_node(&self.root, 0, f)
    }
}

impl ArcNode {
    fn name(&self) -> &str {
        match self {
            ArcNode::File { name, .. } | ArcNode::Directory { name, .. } => name
        }
    }
}

impl Arc {
    pub fn from_file(path: &str) -> Self {
        let bytes = std::fs::read(path)
            .expect("failed to read file");

        Self::from_bytes(&bytes).unwrap()
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        let mut reader = EndianReader::new(data, Endianess::Big);
        let magic = reader.read_u32();

        if magic != MAGIC {
            return Err(format!("File magic does not match: {:x}", magic));
        }

        let root_off = reader.read_u32();
        reader.seek((root_off + 8) as usize);  // Skip header size and data offset

        let node_count = reader.read_u32();
        if node_count == 0 {
            return Err("U8 archive is missing its root node!".to_string());
        }

        let str_tbl_off = root_off + node_count * 12;

        // Read child nodes
        reader.seek(root_off as usize);
        let mut index = 0;

        let root = Self::read_node(&mut reader, data, str_tbl_off as usize, &mut index)?;
        Ok(Arc { root })
    }

    pub fn to_file(&self, path: &str) -> std::io::Result<()> {
        std::fs::write(path, self.as_bytes())
    }

    pub fn as_bytes(&self) -> Vec<u8> {
        let mut entries = Vec::new();
        Self::flatten(&self.root, 0, &mut entries);

        // Build the string table
        let mut str_tbl = Vec::new();
        for entry in &mut entries {
            entry.name_offset = str_tbl.len() as u32;
            str_tbl.extend_from_slice(entry.node.name().as_bytes());
            str_tbl.push(0);
        }

        // Header metrics
        let header_size = entries.len() * 12 + str_tbl.len();
        let data_off = align(ROOT_OFF + header_size, 0x20);

        // Set the data offsets for every file
        let mut cursor = data_off;
        for entry in &mut entries {
            if let ArcNode::File { data, .. } = entry.node {
                cursor = align(cursor, 0x20);
                entry.data_offset = cursor as u32;
                cursor += data.len();
            }
        }

        let mut writer = EndianWriter::new(Endianess::Big);

        // 1. Header (0x20 bytes)
        writer.write_u32(MAGIC);
        writer.write_u32(ROOT_OFF as u32);
        writer.write_u32(header_size as u32);
        writer.write_u32(data_off as u32);
        writer.write_bytes(&[0u8; 16]); // 16 bytes reserved padding

        // 2. Node table (12 bytes per entry)
        for entry in &entries {
            match entry.node {
                ArcNode::File { data, .. } => {
                    writer.write_u8(0);
                    writer.write_u24(entry.name_offset);
                    writer.write_u32(entry.data_offset);
                    writer.write_u32(data.len() as u32);
                }
                ArcNode::Directory { .. } => {
                    writer.write_u8(1);
                    writer.write_u24(entry.name_offset);
                    writer.write_u32(entry.parent_idx);
                    writer.write_u32(entry.end_index);
                }
            }
        }

        // 3. String table
        writer.write_bytes(&str_tbl);
        writer.align(0x20);

        // 4. File data (32-byte aligned)
        for entry in &entries {
            if let ArcNode::File { data, .. } = entry.node {
                writer.align(0x20);
                writer.write_bytes(data);
            }
        }

        writer.into_bytes()
    }

    //
    // Private helper functions
    //

    fn read_node(
        reader: &mut EndianReader,
        data: &[u8],
        str_tbl_off: usize,
        index: &mut usize
    ) -> Result<ArcNode, String> {
        let node_type = reader.read_u8();

        // Get the name of the file or dir for later
        let name_off = reader.read_u24() as usize;
        let curr_off = reader.pos();
        reader.seek(name_off + str_tbl_off);
        let name = reader.read_str();
        reader.seek(curr_off);

        *index += 1;
        match node_type {
            // 0 == ArcFile
            0 => {
                let data_off = reader.read_u32() as usize;
                let file_size = reader.read_u32() as usize;

                let file_data = data
                    .get(data_off..data_off + file_size)
                    .ok_or("File data out of bounds!")?
                    .to_vec();

                Ok(ArcNode::File { name, data: file_data })
            }

            // 1 == ArcDir
            1 => {
                let _parent_idx = reader.read_u32();
                let end_index = reader.read_u32() as usize;

                let mut children = Vec::new();
                while *index < end_index {
                    children.push(Self::read_node(reader, data, str_tbl_off, index)?);
                }
                Ok(ArcNode::Directory { name, children })
            }
            _ => Err(format!("Unknown U8 node type: {node_type}")),
        }
    }

    fn fmt_node(node: &ArcNode, indent: usize, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pad = "  ".repeat(indent);
        match node {
            ArcNode::File { name, data } => {
                writeln!(f, "{pad}{name} ({} bytes)", data.len())
            }
            ArcNode::Directory { name, children } => {
                writeln!(f, "{pad}{name}/")?;
                for child in children {
                    Self::fmt_node(child, indent + 1, f)?;
                }
                Ok(())
            }
        }
    }

    fn flatten<'a>(node: &'a ArcNode, parent_idx: u32, entries: &mut Vec<FlatEntry<'a>>) {
        let my_idx = entries.len();
        entries.push(FlatEntry {
            node,
            name_offset: 0,
            parent_idx,
            end_index: 0,
            data_offset: 0,
        });

        if let ArcNode::Directory { children, .. } = node {
            for child in children {
                Self::flatten(child, my_idx as u32, entries);
            }
        }
        entries[my_idx].end_index = entries.len() as u32;
    }
}