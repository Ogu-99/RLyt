use crate::io::{EndianReader, Endianess};

const MAGIC: u32 = 0x55AA_382D;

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

impl Arc {
    pub fn from_file(data: &[u8]) -> Result<Self, String> {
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
}